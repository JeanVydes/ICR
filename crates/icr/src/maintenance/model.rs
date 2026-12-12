//! Durable operational state of maintenance tasks.
//!
//! This is operational state, never Registry knowledge: it records which task is
//! claimed by which attempt, when its lease expires and what it has produced.
//! Git remains authoritative for accepted knowledge.
//!
//! Two properties are load-bearing under concurrency and restart:
//!
//! - A claim is atomic: one attempt owns a task at a time.
//! - A lease is fenced: an expired worker cannot settle a newer attempt. The
//!   attempt identity is compared, not just the task, so a stale worker's
//!   settlement is refused even if it reconnects after its lease expired.

use crate::identity::RevisionId;
use serde::{Deserialize, Serialize};

/// Where a maintenance task stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    /// Waiting to be claimed.
    Pending,
    /// Held by one attempt until its lease expires.
    Claimed {
        /// The owning attempt.
        attempt: AttemptId,
        /// When the lease expires, in milliseconds since the epoch.
        expires_at: u64,
    },
    /// Running under the owning attempt.
    Running {
        /// The owning attempt.
        attempt: AttemptId,
        /// The owning lease deadline in milliseconds since the epoch.
        expires_at: u64,
    },
    /// Produced a candidate awaiting review.
    AwaitingReview {
        /// The owning attempt.
        attempt: AttemptId,
    },
    /// Reviewed and ready for integration.
    ReadyForIntegration {
        /// The owning attempt.
        attempt: AttemptId,
    },
    /// Finished successfully.
    Completed,
    /// Failed with a reason.
    Failed {
        /// Why.
        reason: String,
    },
    /// Cancelled by the operator.
    Cancelled,
    /// Waiting for a retry at a deadline.
    RetryScheduled {
        /// When the retry is due.
        due_at: u64,
    },
    /// Cannot proceed until an external condition changes.
    Blocked {
        /// What it waits for.
        reason: String,
    },
    /// The outcome is unknown, such as after a crash mid-effect.
    Indeterminate {
        /// What is uncertain.
        reason: String,
    },
}

/// The identity of one execution attempt of a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AttemptId(u64);

impl AttemptId {
    /// The attempt with this number.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Its number.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// One maintenance task and its operational record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRecord {
    /// The task identity.
    pub id: String,
    /// Where it stands.
    pub state: TaskState,
    /// The next attempt number, which fences stale workers.
    pub next_attempt: u64,
    /// The Registry revision the task was admitted against.
    pub base: Option<RevisionId>,
    /// Typed, host-authorized execution input; absence denotes a legacy task.
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
}

/// Why an operational transition is not allowed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TaskError {
    /// No task has that identity.
    #[error("unknown task {0}")]
    UnknownTask(String),
    /// The task is not pending and has no live lease.
    #[error("task {0} is not claimable")]
    NotClaimable(String),
    /// The attempt does not own the task any more.
    #[error("attempt {attempt} does not own task {task}")]
    StaleAttempt {
        /// The task.
        task: String,
        /// The attempt that tried.
        attempt: u64,
    },
    /// The lease has expired.
    #[error("the lease of attempt {attempt} on task {task} expired")]
    LeaseExpired {
        /// The task.
        task: String,
        /// The attempt.
        attempt: u64,
    },
}

mod store;
pub use store::TaskStore;
