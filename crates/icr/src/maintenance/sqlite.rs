//! SQLite-backed operational task state with cross-process transactions.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use super::{AttemptId, TaskError, TaskRecord, TaskState, TaskStore};
mod helpers;
mod types;
use crate::identity::RevisionId;
use helpers::{enqueue_due_tx, load_model, validate_id};
pub use types::{DeliveryAdmission, ScheduleRecord, StoreError};

/// Durable task storage shared safely by multiple worker processes.
///
/// Each mutation opens a SQLite connection and uses `BEGIN IMMEDIATE`, making
/// admission, lease acquisition, fencing and schedule advancement atomic across
/// processes. SQLite's WAL and synchronous FULL settings provide crash recovery.
#[derive(Clone, Debug)]
pub struct SqliteTaskStore {
    path: PathBuf,
}

impl SqliteTaskStore {
    /// Opens or creates the task database and applies its schema.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let store = Self {
            path: path.as_ref().to_owned(),
        };
        let connection = store.connect()?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks (
                 id TEXT PRIMARY KEY NOT NULL,
                 record_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS schedules (
                 id TEXT PRIMARY KEY NOT NULL,
                 interval_ms INTEGER NOT NULL CHECK(interval_ms > 0),
                 next_due_ms INTEGER NOT NULL,
                 base_revision TEXT,
                 enabled INTEGER NOT NULL CHECK(enabled IN (0, 1))
             );
             CREATE TABLE IF NOT EXISTS webhook_deliveries (
                 delivery_id TEXT PRIMARY KEY NOT NULL,
                 fingerprint BLOB NOT NULL,
                 task_id TEXT NOT NULL
             );",
        )?;
        Ok(store)
    }

    /// Admits a task once. Repeated identities are idempotent.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn admit(&self, id: &str, base: Option<RevisionId>) -> Result<bool, StoreError> {
        validate_id(id)?;
        let record = TaskRecord {
            id: id.to_owned(),
            state: TaskState::Pending,
            next_attempt: 0,
            base,
        };
        let json = serde_json::to_string(&record)?;
        let connection = self.connect()?;
        let changed = connection.execute(
            "INSERT OR IGNORE INTO tasks(id, record_json) VALUES (?1, ?2)",
            params![id, json],
        )?;
        Ok(changed == 1)
    }

    /// Records a webhook delivery and admits its task in one transaction.
    /// The caller must authenticate and validate the event before calling.
    ///
    /// # Errors
    /// Returns an error if the database operation fails or the identifiers are invalid.
    pub fn admit_delivery(
        &self,
        delivery_id: &str,
        fingerprint: &[u8],
        task_id: &str,
        base: Option<RevisionId>,
    ) -> Result<DeliveryAdmission, StoreError> {
        validate_id(delivery_id)?;
        validate_id(task_id)?;
        if fingerprint.len() != 32 {
            return Err(StoreError::InvalidInput(
                "webhook fingerprint must be SHA-256",
            ));
        }
        self.with_tx(|tx| {
            let existing: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT fingerprint FROM webhook_deliveries WHERE delivery_id=?1",
                    [delivery_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(existing) = existing {
                return Ok(if existing == fingerprint {
                    DeliveryAdmission::Duplicate
                } else {
                    DeliveryAdmission::Conflict
                });
            }
            let record = TaskRecord {
                id: task_id.to_owned(),
                state: TaskState::Pending,
                next_attempt: 0,
                base,
            };
            tx.execute(
                "INSERT INTO webhook_deliveries(delivery_id,fingerprint,task_id) VALUES (?1,?2,?3)",
                params![delivery_id, fingerprint, task_id],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO tasks(id,record_json) VALUES (?1,?2)",
                params![task_id, serde_json::to_string(&record)?],
            )?;
            Ok(DeliveryAdmission::Admitted)
        })
    }

    /// Reads the latest persisted task record.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn get(&self, id: &str) -> Result<Option<TaskRecord>, StoreError> {
        let connection = self.connect()?;
        let json: Option<String> = connection
            .query_row("SELECT record_json FROM tasks WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        json.map(|value| serde_json::from_str(&value).map_err(StoreError::from))
            .transpose()
    }

    /// Acquires a lease atomically; competing processes receive one owner.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn claim(&self, id: &str, now: u64, expires_at: u64) -> Result<AttemptId, StoreError> {
        self.transition(id, |model| model.claim(id, now, expires_at))
    }

    /// Starts an attempt only while its lease remains valid.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn start(&self, id: &str, attempt: &AttemptId, now: u64) -> Result<(), StoreError> {
        self.transition(id, |model| model.start(id, attempt, now))
    }

    /// Moves a running attempt to review.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn settle(&self, id: &str, attempt: &AttemptId) -> Result<(), StoreError> {
        self.transition(id, |model| model.settle(id, attempt))
    }

    /// Records a worker failure as indeterminate, fenced by the owning attempt.
    ///
    /// # Errors
    /// Returns an error when storage fails or the attempt no longer owns the task.
    pub fn fail_indeterminate(
        &self,
        id: &str,
        attempt: &AttemptId,
        reason: &str,
    ) -> Result<(), StoreError> {
        self.transition(id, |model| {
            let record = model
                .get(id)
                .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
            if !matches!(record.state, TaskState::Running { attempt: owner } if owner == *attempt) {
                return Err(TaskError::StaleAttempt {
                    task: id.to_owned(),
                    attempt: attempt.as_u64(),
                });
            }
            model.mark_indeterminate(id, reason);
            Ok(())
        })
    }

    /// Makes unfinished work indeterminate after restart; it is never retried
    /// automatically because an external effect may already have happened.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn recover(&self, now: u64) -> Result<Vec<String>, StoreError> {
        self.with_tx(|tx| {
            let mut statement = tx.prepare("SELECT id, record_json FROM tasks ORDER BY id")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut changed = Vec::new();
            for row in rows {
                let (id, json) = row?;
                let record: TaskRecord = serde_json::from_str(&json)?;
                let expired = match record.state {
                    TaskState::Claimed { expires_at, .. } => expires_at <= now,
                    TaskState::Running { .. } => true,
                    _ => false,
                };
                if expired {
                    let mut model = TaskStore::new();
                    model.admit(id.clone(), record.base.clone());
                    // Keep the fencing sequence after restart.
                    model.restore_record(record);
                    model.mark_indeterminate(
                        &id,
                        "the owning attempt did not settle before restart",
                    );
                    let updated = model
                        .get(&id)
                        .ok_or(StoreError::InvalidInput("recovery lost task"))?;
                    tx.execute(
                        "UPDATE tasks SET record_json = ?2 WHERE id = ?1",
                        params![id, serde_json::to_string(updated)?],
                    )?;
                    changed.push(id);
                }
            }
            Ok(changed)
        })
    }

    /// Adds or replaces a schedule definition.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn upsert_schedule(&self, schedule: &ScheduleRecord) -> Result<(), StoreError> {
        validate_id(&schedule.id)?;
        if schedule.id.len() > 220 {
            return Err(StoreError::InvalidInput(
                "schedule identity exceeds 220 bytes",
            ));
        }
        if schedule.interval_ms == 0
            || schedule.interval_ms > i64::MAX as u64
            || schedule.next_due_ms > i64::MAX as u64
        {
            return Err(StoreError::InvalidInput(
                "schedule interval or time out of range",
            ));
        }
        let connection = self.connect()?;
        connection.execute(
            "INSERT INTO schedules(id, interval_ms, next_due_ms, base_revision, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET interval_ms=excluded.interval_ms,
             next_due_ms=excluded.next_due_ms, base_revision=excluded.base_revision, enabled=excluded.enabled",
            params![schedule.id, i64::try_from(schedule.interval_ms).map_err(|_| StoreError::InvalidInput("schedule interval out of range"))?, i64::try_from(schedule.next_due_ms).map_err(|_| StoreError::InvalidInput("schedule time out of range"))?,
                schedule.base.as_ref().map(ToString::to_string), schedule.enabled],
        )?;
        Ok(())
    }

    /// Atomically enqueues up to 1,000 due ticks and advances schedule cursors.
    /// Task ids include schedule identity and scheduled timestamp, so restarts
    /// and repeated polls cannot duplicate a scheduled run.
    ///
    /// # Errors
    /// Returns an error when persistent storage, input validation or a task transition fails.
    pub fn enqueue_due(&self, now: u64) -> Result<Vec<String>, StoreError> {
        if now > i64::MAX as u64 {
            return Err(StoreError::InvalidInput("timestamp out of range"));
        }
        self.with_tx(|tx| enqueue_due_tx(tx, now))
    }

    fn transition<T>(
        &self,
        id: &str,
        apply: impl FnOnce(&mut TaskStore) -> Result<T, TaskError>,
    ) -> Result<T, StoreError> {
        validate_id(id)?;
        self.with_tx(|tx| {
            let mut model = load_model(tx, id)?;
            let result = apply(&mut model)?;
            let record = model
                .get(id)
                .ok_or(StoreError::InvalidInput("transition lost task"))?;
            tx.execute(
                "UPDATE tasks SET record_json=?2 WHERE id=?1",
                params![id, serde_json::to_string(record)?],
            )?;
            Ok(result)
        })
    }

    fn with_tx<T>(
        &self,
        operation: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut connection = self.connect()?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let output = operation(&tx)?;
        tx.commit()?;
        Ok(output)
    }

    fn connect(&self) -> Result<Connection, StoreError> {
        let connection = Connection::open(&self.path)?;
        connection.busy_timeout(Duration::from_secs(10))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;",
        )?;
        Ok(connection)
    }
}
