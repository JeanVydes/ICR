//! Persistent task and schedule data contracts.

use crate::{identity::RevisionId, maintenance::TaskError};
use serde::{Deserialize, Serialize};

/// Failure opening or updating operational storage.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite operation failed.
    #[error("task database error: {0}")]
    Sql(#[from] rusqlite::Error),
    /// Persisted task state is invalid or unsupported.
    #[error("invalid persisted task record: {0}")]
    Record(#[from] serde_json::Error),
    /// The task model rejected a state transition.
    #[error(transparent)]
    Task(#[from] TaskError),
    /// An identifier or schedule interval is outside supported bounds.
    #[error("invalid task store input: {0}")]
    InvalidInput(&'static str),
    /// A task identity was reused for different immutable input.
    #[error("task identity {id} was reused with different input")]
    TaskIdentityConflict {
        /// Reused task identity.
        id: String,
    },
    /// A timestamp or sequence could not be incremented safely.
    #[error("task schedule timestamp overflow")]
    Overflow,
}

/// A persisted periodic schedule. `next_due_ms` is advanced in the same
/// transaction that creates its uniquely identified task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleRecord {
    /// Stable operator-assigned schedule identity.
    pub id: String,
    /// Recurrence period in milliseconds.
    pub interval_ms: u64,
    /// Due time in milliseconds since the Unix epoch.
    pub next_due_ms: u64,
    /// Registry revision captured for generated tasks.
    pub base: Option<RevisionId>,
    /// Whether this schedule is active.
    pub enabled: bool,
    /// Immutable typed research configuration copied to each admitted task.
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
}

/// Result of idempotent authenticated webhook admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryAdmission {
    /// First delivery was recorded and its task admitted atomically.
    Admitted,
    /// Exact duplicate was already admitted.
    Duplicate,
    /// The delivery identity was reused with different authenticated content.
    Conflict,
}
