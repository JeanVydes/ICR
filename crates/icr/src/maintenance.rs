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

use std::collections::BTreeMap;

use crate::identity::RevisionId;

/// Where a maintenance task stands.
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRecord {
    /// The task identity.
    pub id: String,
    /// Where it stands.
    pub state: TaskState,
    /// The next attempt number, which fences stale workers.
    pub next_attempt: u64,
    /// The Registry revision the task was admitted against.
    pub base: Option<RevisionId>,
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

/// The durable set of tasks and their attempts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskStore {
    tasks: BTreeMap<String, TaskRecord>,
}

impl TaskStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a pending task, if its identity is new.
    ///
    /// Returns `false` when a task with that identity already exists, which
    /// makes a duplicate trigger harmless.
    pub fn admit(&mut self, id: impl Into<String>, base: Option<RevisionId>) -> bool {
        let id = id.into();
        if self.tasks.contains_key(&id) {
            return false;
        }
        self.tasks.insert(
            id.clone(),
            TaskRecord {
                id,
                state: TaskState::Pending,
                next_attempt: 0,
                base,
            },
        );
        true
    }

    /// The record of `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&TaskRecord> {
        self.tasks.get(id)
    }

    /// Claims `id` for a new attempt at `now`, holding it until `expires_at`.
    ///
    /// # Errors
    ///
    /// Returns [`TaskError::UnknownTask`] for an unknown identity and
    /// [`TaskError::NotClaimable`] when another live attempt holds it.
    pub fn claim(&mut self, id: &str, now: u64, expires_at: u64) -> Result<AttemptId, TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        let claimable = match &record.state {
            TaskState::Pending | TaskState::Completed | TaskState::Failed { .. } => true,
            TaskState::Claimed { expires_at, .. } => *expires_at <= now,
            TaskState::RetryScheduled { due_at } => *due_at <= now,
            TaskState::Running { .. }
            | TaskState::AwaitingReview { .. }
            | TaskState::ReadyForIntegration { .. }
            | TaskState::Cancelled
            | TaskState::Blocked { .. }
            | TaskState::Indeterminate { .. } => false,
        };
        if !claimable {
            return Err(TaskError::NotClaimable(id.to_owned()));
        }
        let attempt = AttemptId::new(record.next_attempt);
        record.next_attempt = record.next_attempt.saturating_add(1);
        record.state = TaskState::Claimed {
            attempt,
            expires_at,
        };
        Ok(attempt)
    }

    /// Moves a claimed task to running.
    ///
    /// # Errors
    ///
    /// Returns [`TaskError::StaleAttempt`] when `attempt` does not own it, and
    /// [`TaskError::LeaseExpired`] when the lease ended at `now`.
    pub fn start(&mut self, id: &str, attempt: &AttemptId, now: u64) -> Result<(), TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        match &record.state {
            TaskState::Claimed {
                attempt: owner,
                expires_at,
            } if owner == attempt => {
                if *expires_at <= now {
                    return Err(TaskError::LeaseExpired {
                        task: id.to_owned(),
                        attempt: attempt.as_u64(),
                    });
                }
            }
            _ => return Err(stale(id, *attempt)),
        }
        record.state = TaskState::Running { attempt: *attempt };
        Ok(())
    }

    /// Settles a task as awaiting review, only by the owning attempt.
    ///
    /// # Errors
    ///
    /// Returns [`TaskError::StaleAttempt`] when `attempt` does not own it.
    pub fn settle(&mut self, id: &str, attempt: &AttemptId) -> Result<(), TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        match &record.state {
            TaskState::Running { attempt: owner } if owner == attempt => {}
            _ => return Err(stale(id, *attempt)),
        }
        record.state = TaskState::AwaitingReview { attempt: *attempt };
        Ok(())
    }

    /// Marks a task indeterminate after a restart with an unknown outcome.
    ///
    /// A task whose attempt disappeared mid-effect must not be silently
    /// retried: its external effects are unknown until reconciled.
    pub fn mark_indeterminate(&mut self, id: &str, reason: impl Into<String>) {
        if let Some(record) = self.tasks.get_mut(id) {
            record.state = TaskState::Indeterminate {
                reason: reason.into(),
            };
        }
    }

    /// Cancels a task, whatever its state.
    pub fn cancel(&mut self, id: &str) {
        if let Some(record) = self.tasks.get_mut(id) {
            record.state = TaskState::Cancelled;
        }
    }

    /// Reconciles after a restart at `now`: a lease that expired without a
    /// settlement becomes indeterminate rather than silently retryable.
    ///
    /// Returns the reconciled task identities, in order.
    pub fn recover(&mut self, now: u64) -> Vec<String> {
        let mut recovered = Vec::new();
        for (id, record) in &mut self.tasks {
            let expired = match &record.state {
                TaskState::Claimed { expires_at, .. } => *expires_at <= now,
                TaskState::Running { .. } => true,
                _ => false,
            };
            if expired {
                record.state = TaskState::Indeterminate {
                    reason: "the owning attempt did not settle before restart".to_owned(),
                };
                recovered.push(id.clone());
            }
        }
        recovered
    }
}

/// The stale-attempt error for `id` and `attempt`.
fn stale(id: &str, attempt: AttemptId) -> TaskError {
    TaskError::StaleAttempt {
        task: id.to_owned(),
        attempt: attempt.as_u64(),
    }
}
