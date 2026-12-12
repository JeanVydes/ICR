//! In-memory task state transition model.

use super::{AttemptId, TaskError, TaskRecord, TaskState};
use crate::identity::RevisionId;
use std::collections::BTreeMap;

/// The durable set of tasks and their attempts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskStore {
    tasks: BTreeMap<String, TaskRecord>,
}

impl TaskStore {
    pub(crate) fn restore_record(&mut self, record: TaskRecord) {
        self.tasks.insert(record.id.clone(), record);
    }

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
        self.admit_with_payload(id, base, None)
    }

    /// Adds a pending task with immutable execution input, if its identity is new.
    pub fn admit_with_payload(
        &mut self,
        id: impl Into<String>,
        base: Option<RevisionId>,
        payload: Option<serde_json::Value>,
    ) -> bool {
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
                payload,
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
            TaskState::Pending => true,
            TaskState::Claimed { expires_at, .. } => *expires_at <= now,
            TaskState::RetryScheduled { due_at } => *due_at <= now,
            TaskState::Running { .. }
            | TaskState::Completed
            | TaskState::Failed { .. }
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
        let expires_at = match &record.state {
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
                *expires_at
            }
            _ => return Err(stale(id, *attempt)),
        };
        record.state = TaskState::Running {
            attempt: *attempt,
            expires_at,
        };
        Ok(())
    }

    /// Settles a task as awaiting review, only by the owning attempt.
    ///
    /// # Errors
    ///
    /// Returns [`TaskError::StaleAttempt`] when `attempt` does not own it, or
    /// [`TaskError::LeaseExpired`] after its lease deadline.
    pub fn settle(&mut self, id: &str, attempt: &AttemptId, now: u64) -> Result<(), TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        match &record.state {
            TaskState::Running {
                attempt: owner,
                expires_at,
            } if owner == attempt && *expires_at > now => {}
            TaskState::Running { attempt: owner, .. } if owner == attempt => {
                return Err(TaskError::LeaseExpired {
                    task: id.to_owned(),
                    attempt: attempt.as_u64(),
                });
            }
            _ => return Err(stale(id, *attempt)),
        }
        record.state = TaskState::AwaitingReview { attempt: *attempt };
        Ok(())
    }

    /// Schedules a retry only while the current attempt is still claimed and has not started.
    ///
    /// This supports safe preflight deferral; once execution starts, callers must
    /// reconcile the external effect before attempting another run.
    ///
    /// # Errors
    /// Returns [`TaskError::StaleAttempt`] for a different owner or
    /// [`TaskError::NotClaimable`] if execution has started or the state changed.
    pub fn schedule_retry(
        &mut self,
        id: &str,
        attempt: &AttemptId,
        due_at: u64,
    ) -> Result<(), TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        match &record.state {
            TaskState::Claimed { attempt: owner, .. } if owner == attempt => {
                record.state = TaskState::RetryScheduled { due_at };
                Ok(())
            }
            TaskState::Claimed { .. } => Err(stale(id, *attempt)),
            _ => Err(TaskError::NotClaimable(id.to_owned())),
        }
    }

    /// Fails a task after a rejected preflight, before execution can cause effects.
    ///
    /// # Errors
    /// Returns [`TaskError::UnknownTask`] for an unknown identity or
    /// [`TaskError::StaleAttempt`] when the caller does not own its claim.
    pub fn fail_preflight(
        &mut self,
        id: &str,
        attempt: &AttemptId,
        reason: impl Into<String>,
    ) -> Result<(), TaskError> {
        let record = self
            .tasks
            .get_mut(id)
            .ok_or_else(|| TaskError::UnknownTask(id.to_owned()))?;
        match &record.state {
            TaskState::Claimed { attempt: owner, .. } if owner == attempt => {
                record.state = TaskState::Failed {
                    reason: reason.into(),
                };
                Ok(())
            }
            TaskState::Claimed { .. } => Err(stale(id, *attempt)),
            _ => Err(TaskError::NotClaimable(id.to_owned())),
        }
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
                TaskState::Claimed { expires_at, .. } | TaskState::Running { expires_at, .. } => {
                    *expires_at <= now
                }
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
