//! Durable task admission, schedules, and proposal identity records.

use crate::{identity::RevisionId, maintenance::TaskState};
use rusqlite::{OptionalExtension, params};

use super::{
    DeliveryAdmission, ScheduleRecord, SqliteTaskStore, StoreError, TaskRecord,
    helpers::validate_id,
};

impl SqliteTaskStore {
    /// Admits a task once. Repeated identities are idempotent.
    ///
    /// # Errors
    /// Returns an error when the identity, payload or SQLite operation is invalid.
    pub fn admit(&self, id: &str, base: Option<RevisionId>) -> Result<bool, StoreError> {
        self.admit_with_payload(id, base, None)
    }

    /// Admits a task with immutable host-authorized execution input.
    ///
    /// # Errors
    /// Returns an error when the identity, payload or SQLite operation is invalid.
    pub fn admit_with_payload(
        &self,
        id: &str,
        base: Option<RevisionId>,
        payload: Option<serde_json::Value>,
    ) -> Result<bool, StoreError> {
        validate_id(id)?;
        validate_payload(payload.as_ref())?;
        let record = TaskRecord {
            id: id.to_owned(),
            state: TaskState::Pending,
            next_attempt: 0,
            base,
            payload,
        };
        self.with_tx(|tx| {
            let existing: Option<String> = tx
                .query_row("SELECT record_json FROM tasks WHERE id=?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            if let Some(existing) = existing {
                let existing: TaskRecord = serde_json::from_str(&existing)?;
                if existing.base == record.base && existing.payload == record.payload {
                    return Ok(false);
                }
                return Err(StoreError::TaskIdentityConflict { id: id.to_owned() });
            }
            tx.execute(
                "INSERT INTO tasks(id, record_json) VALUES (?1, ?2)",
                params![id, serde_json::to_string(&record)?],
            )?;
            Ok(true)
        })
    }

    /// Records a webhook delivery and admits its task in one transaction.
    ///
    /// # Errors
    /// Returns an error when the delivery or task input is invalid or SQLite fails.
    pub fn admit_delivery(
        &self,
        delivery_id: &str,
        fingerprint: &[u8],
        task_id: &str,
        base: Option<RevisionId>,
    ) -> Result<DeliveryAdmission, StoreError> {
        self.admit_delivery_with_payload(delivery_id, fingerprint, task_id, base, None)
    }

    /// Admits an authenticated delivery and its typed task input atomically.
    ///
    /// # Errors
    /// Returns an error when the delivery, payload or SQLite operation is invalid.
    pub fn admit_delivery_with_payload(
        &self,
        delivery_id: &str,
        fingerprint: &[u8],
        task_id: &str,
        base: Option<RevisionId>,
        payload: Option<serde_json::Value>,
    ) -> Result<DeliveryAdmission, StoreError> {
        validate_id(delivery_id)?;
        validate_id(task_id)?;
        validate_payload(payload.as_ref())?;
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
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=?1)",
                [task_id],
                |row| row.get(0),
            )?;
            if exists {
                return Err(StoreError::TaskIdentityConflict {
                    id: task_id.to_owned(),
                });
            }
            let record = TaskRecord {
                id: task_id.to_owned(),
                state: TaskState::Pending,
                next_attempt: 0,
                base,
                payload,
            };
            tx.execute(
                "INSERT INTO webhook_deliveries(delivery_id,fingerprint,task_id) VALUES (?1,?2,?3)",
                params![delivery_id, fingerprint, task_id],
            )?;
            tx.execute(
                "INSERT INTO tasks(id,record_json) VALUES (?1,?2)",
                params![task_id, serde_json::to_string(&record)?],
            )?;
            Ok(DeliveryAdmission::Admitted)
        })
    }

    /// Binds a proposal identity to exact content, base and candidate digests.
    ///
    /// # Errors
    /// Returns an error when identity or digest input is invalid or SQLite fails.
    pub fn admit_proposal(
        &self,
        proposal_id: &str,
        fingerprint: &str,
        base_revision: &RevisionId,
        candidate_digest: &str,
    ) -> Result<DeliveryAdmission, StoreError> {
        validate_id(proposal_id)?;
        if !valid_digest(fingerprint) || !valid_digest(candidate_digest) {
            return Err(StoreError::InvalidInput(
                "proposal identity digest is malformed",
            ));
        }
        self.with_tx(|tx| {
            let existing: Option<(String, String, String)> = tx.query_row(
                "SELECT fingerprint, base_revision, candidate_digest FROM proposal_admissions WHERE proposal_id=?1",
                [proposal_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            ).optional()?;
            if let Some((known, base, digest)) = existing {
                return Ok(if known == fingerprint && base == base_revision.to_string() && digest == candidate_digest { DeliveryAdmission::Duplicate } else { DeliveryAdmission::Conflict });
            }
            tx.execute(
                "INSERT INTO proposal_admissions(proposal_id,fingerprint,base_revision,candidate_digest) VALUES (?1,?2,?3,?4)",
                params![proposal_id, fingerprint, base_revision.to_string(), candidate_digest],
            )?;
            Ok(DeliveryAdmission::Admitted)
        })
    }

    /// Checks whether this base/digest pair was admitted together.
    ///
    /// # Errors
    /// Returns an error when the digest is malformed or SQLite fails.
    pub fn candidate_was_admitted(
        &self,
        base_revision: &RevisionId,
        candidate_digest: &str,
    ) -> Result<bool, StoreError> {
        if !valid_digest(candidate_digest) {
            return Err(StoreError::InvalidInput("candidate digest is malformed"));
        }
        self.with_tx(|tx| tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM proposal_admissions WHERE base_revision=?1 AND candidate_digest=?2)",
            params![base_revision.to_string(), candidate_digest], |row| row.get(0),
        ).map_err(StoreError::from))
    }

    /// Adds or replaces a persistent schedule definition.
    ///
    /// # Errors
    /// Returns an error when the schedule or payload is invalid or SQLite fails.
    pub fn upsert_schedule(&self, schedule: &ScheduleRecord) -> Result<(), StoreError> {
        validate_id(&schedule.id)?;
        validate_payload(schedule.payload.as_ref())?;
        if schedule.id.len() > 220
            || schedule.interval_ms == 0
            || schedule.interval_ms > i64::MAX as u64
            || schedule.next_due_ms > i64::MAX as u64
        {
            return Err(StoreError::InvalidInput(
                "schedule identity, interval or time out of range",
            ));
        }
        let connection = self.connect()?;
        connection.execute(
            "INSERT INTO schedules(id,interval_ms,next_due_ms,base_revision,payload_json,enabled) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET interval_ms=excluded.interval_ms,next_due_ms=excluded.next_due_ms,
             base_revision=excluded.base_revision,payload_json=excluded.payload_json,enabled=excluded.enabled",
            params![schedule.id, i64::try_from(schedule.interval_ms).map_err(|_| StoreError::InvalidInput("schedule interval out of range"))?, i64::try_from(schedule.next_due_ms).map_err(|_| StoreError::InvalidInput("schedule time out of range"))?, schedule.base.as_ref().map(ToString::to_string), schedule.payload.as_ref().map(serde_json::to_string).transpose()?, schedule.enabled],
        )?;
        Ok(())
    }
}

fn validate_payload(payload: Option<&serde_json::Value>) -> Result<(), StoreError> {
    if payload.is_some_and(|value| {
        serde_json::to_vec(value).map_or(true, |bytes| bytes.len() > 4 * 1024 * 1024)
    }) {
        return Err(StoreError::InvalidInput("task payload exceeds 4 MiB"));
    }
    Ok(())
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
