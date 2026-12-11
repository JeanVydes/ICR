//! Fenced execution of one durable maintenance task.

use super::{AttemptId, SqliteTaskStore, StoreError, TaskRecord};

/// Result of a worker execution, including the fencing token used.
#[derive(Debug)]
pub struct WorkerResult<T> {
    /// The owning attempt number.
    pub attempt: AttemptId,
    /// The worker's result.
    pub output: T,
}

/// Results for one scheduler poll, preserving individual task failures.
pub type WorkerBatch<T, E> = Vec<Result<WorkerResult<T>, WorkerError<E>>>;

/// Run one task under an atomic lease.
///
/// The callback receives the durable task record only after the lease is
/// claimed and started. If it fails, the task is immediately marked
/// indeterminate rather than silently repeated.
///
/// # Errors
/// Returns an error when durable transitions fail, the lease overflows, or the
/// execution callback returns an error.
pub fn run_one<T, E: std::fmt::Debug>(
    store: &SqliteTaskStore,
    task_id: &str,
    now_ms: u64,
    lease_ms: u64,
    execute: impl FnOnce(&TaskRecord) -> Result<T, E>,
) -> Result<WorkerResult<T>, WorkerError<E>> {
    let expires_at = now_ms
        .checked_add(lease_ms)
        .ok_or(WorkerError::TimeOverflow)?;
    let attempt = store.claim(task_id, now_ms, expires_at)?;
    store.start(task_id, &attempt, now_ms)?;
    let record = store.get(task_id)?.ok_or(WorkerError::MissingAfterClaim)?;
    let output = match execute(&record) {
        Ok(output) => output,
        Err(error) => {
            store.fail_indeterminate(task_id, &attempt, "worker execution failed")?;
            return Err(WorkerError::Execution(error));
        }
    };
    store.settle(task_id, &attempt)?;
    Ok(WorkerResult { attempt, output })
}

/// Polls durable schedules and then executes each newly admitted task.
///
/// # Errors
/// Returns an error when the scheduler cannot read or advance durable state.
pub fn run_due<T, E: std::fmt::Debug>(
    store: &SqliteTaskStore,
    now_ms: u64,
    lease_ms: u64,
    mut execute: impl FnMut(&TaskRecord) -> Result<T, E>,
) -> Result<WorkerBatch<T, E>, StoreError> {
    let due = store.enqueue_due(now_ms)?;
    Ok(due
        .into_iter()
        .map(|id| run_one(store, &id, now_ms, lease_ms, &mut execute))
        .collect())
}

/// A worker failure, preserving whether the task store or research callback failed.
#[derive(Debug, thiserror::Error)]
pub enum WorkerError<E: std::fmt::Debug> {
    /// Durable state transition failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The task disappeared after its lease was acquired.
    #[error("task disappeared after claim")]
    MissingAfterClaim,
    /// The lease deadline overflowed.
    #[error("worker lease deadline overflow")]
    TimeOverflow,
    /// Research or other task execution failed.
    #[error("task execution failed: {0:?}")]
    Execution(E),
}
