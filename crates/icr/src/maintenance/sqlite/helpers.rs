//! Transaction helpers for SQLite-backed maintenance state.

use super::StoreError;
use crate::{
    identity::RevisionId,
    maintenance::{TaskError, TaskRecord, TaskState, TaskStore},
};
use rusqlite::{OptionalExtension, Transaction, params};

pub(super) fn load_model(tx: &Transaction<'_>, id: &str) -> Result<TaskStore, StoreError> {
    let json: Option<String> = tx
        .query_row("SELECT record_json FROM tasks WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    let record: TaskRecord =
        serde_json::from_str(&json.ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?)?;
    let mut model = TaskStore::new();
    model.admit(id.to_owned(), record.base.clone());
    model.restore_record(record);
    Ok(model)
}

pub(super) fn enqueue_due_tx(tx: &Transaction<'_>, now: u64) -> Result<Vec<String>, StoreError> {
    const MAX_ENQUEUED_PER_POLL: usize = 1_000;
    let now_ms = now;
    let now =
        i64::try_from(now_ms).map_err(|_| StoreError::InvalidInput("timestamp out of range"))?;
    let limit = i64::try_from(MAX_ENQUEUED_PER_POLL)
        .map_err(|_| StoreError::InvalidInput("scheduler batch size out of range"))?;
    let mut statement = tx.prepare("SELECT id, interval_ms, next_due_ms, base_revision, payload_json FROM schedules WHERE enabled=1 AND next_due_ms<=?1 ORDER BY id LIMIT ?2")?;
    let rows = statement.query_map(params![now, limit], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
        ))
    })?;
    let schedules: Vec<_> = rows.collect::<Result<_, _>>()?;
    drop(statement);
    let mut ids = Vec::new();
    for (schedule_id, interval, mut due, base, payload) in schedules {
        while due <= now && ids.len() < MAX_ENQUEUED_PER_POLL {
            let task_id = format!("schedule:{schedule_id}:{due}");
            let revision = base
                .as_deref()
                .map(str::parse::<RevisionId>)
                .transpose()
                .map_err(|_| StoreError::InvalidInput("invalid schedule base revision"))?;
            let payload = payload.as_deref().map(serde_json::from_str).transpose()?;
            let record = TaskRecord {
                id: task_id.clone(),
                state: TaskState::Pending,
                next_attempt: 0,
                base: revision,
                payload,
            };
            tx.execute(
                "INSERT OR IGNORE INTO tasks(id,record_json) VALUES (?1,?2)",
                params![task_id, serde_json::to_string(&record)?],
            )?;
            ids.push(record.id);
            due = due.checked_add(interval).ok_or(StoreError::Overflow)?;
        }
        tx.execute(
            "UPDATE schedules SET next_due_ms=?2 WHERE id=?1",
            params![schedule_id, due],
        )?;
    }
    // Pending work and safely scheduled preflight retries share the worker
    // queue with newly materialized schedule ticks. The worker still claims
    // each id transactionally, so concurrent pollers cannot execute it twice.
    let mut statement = tx.prepare("SELECT id, record_json FROM tasks ORDER BY id")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, json) = row?;
        let record: TaskRecord = serde_json::from_str(&json)?;
        let ready = matches!(record.state, TaskState::Pending)
            || matches!(record.state, TaskState::RetryScheduled { due_at } if due_at <= now_ms);
        if ready && ids.len() < MAX_ENQUEUED_PER_POLL && !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

pub(super) fn validate_id(id: &str) -> Result<(), StoreError> {
    if id.is_empty() || id.len() > 256 || id.chars().any(char::is_control) {
        return Err(StoreError::InvalidInput(
            "identifier must be 1..=256 printable bytes",
        ));
    }
    Ok(())
}
