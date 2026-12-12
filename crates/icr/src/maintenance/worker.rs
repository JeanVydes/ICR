//! Fenced execution of one durable maintenance task.

use super::{AttemptId, SqliteTaskStore, StoreError, TaskRecord};
use std::time::{SystemTime, UNIX_EPOCH};

/// Capped exponential retry behavior for work that fails before execution starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Delay before the first retry, in milliseconds.
    pub initial_delay_ms: u64,
    /// Largest retry delay, in milliseconds.
    pub max_delay_ms: u64,
    /// Maximum number of claims, including the initial attempt.
    pub max_attempts: u64,
}

impl RetryPolicy {
    fn validate(self) -> Result<Self, PreflightWorkerError<(), ()>> {
        if self.initial_delay_ms == 0
            || self.max_delay_ms < self.initial_delay_ms
            || self.max_delay_ms > i64::MAX as u64
            || self.max_attempts == 0
        {
            return Err(PreflightWorkerError::InvalidRetryPolicy);
        }
        Ok(self)
    }
}

/// Outcome of side-effect-free preflight.
#[derive(Debug)]
pub enum PreflightDecision<T, E> {
    /// Preflight passed and produced the input for task execution.
    Ready(T),
    /// A transient preflight failure is safe to retry before task execution.
    Retry(E),
    /// Preflight permanently rejected the task before task execution.
    Reject(E),
}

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
    let settled_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| WorkerError::TimeOverflow)?
        .as_millis();
    let settled_at = u64::try_from(settled_at).map_err(|_| WorkerError::TimeOverflow)?;
    store.settle(task_id, &attempt, settled_at)?;
    Ok(WorkerResult { attempt, output })
}

/// Runs side-effect-free preflight before marking the task as running.
///
/// Only a `PreflightDecision::Retry` may schedule a retry. The retry deadline
/// is durable and capped exponentially; rejection becomes `Failed`. Once the
/// execution callback starts, errors become `Indeterminate` as in [`run_one`].
///
/// # Errors
/// Returns an error on storage failure, invalid retry policy, or when either
/// callback rejects its stage.
pub fn run_one_with_preflight<T, P, PE, E>(
    store: &SqliteTaskStore,
    task_id: &str,
    now_ms: u64,
    lease_ms: u64,
    retry_policy: RetryPolicy,
    preflight: impl FnOnce(&TaskRecord) -> PreflightDecision<P, PE>,
    execute: impl FnOnce(&TaskRecord, P) -> Result<T, E>,
) -> Result<WorkerResult<T>, PreflightWorkerError<PE, E>>
where
    PE: std::fmt::Debug,
    E: std::fmt::Debug,
{
    let retry_policy = retry_policy
        .validate()
        .map_err(|_| PreflightWorkerError::InvalidRetryPolicy)?;
    let expires_at = now_ms
        .checked_add(lease_ms)
        .ok_or(PreflightWorkerError::TimeOverflow)?;
    let attempt = store.claim(task_id, now_ms, expires_at)?;
    let claimed = store
        .get(task_id)?
        .ok_or(PreflightWorkerError::MissingAfterClaim)?;
    let prepared = match preflight(&claimed) {
        PreflightDecision::Ready(input) => input,
        PreflightDecision::Reject(reason) => {
            store.fail_preflight(task_id, &attempt, &format!("{reason:?}"))?;
            return Err(PreflightWorkerError::PreflightRejected(reason));
        }
        PreflightDecision::Retry(reason) => {
            let attempt_number = attempt.as_u64().saturating_add(1);
            if attempt_number >= retry_policy.max_attempts {
                store.fail_preflight(task_id, &attempt, &format!("{reason:?}"))?;
                return Err(PreflightWorkerError::PreflightRetriesExhausted(reason));
            }
            let due_at = store.schedule_retry_with_backoff(
                task_id,
                &attempt,
                now_ms,
                retry_policy.initial_delay_ms,
                retry_policy.max_delay_ms,
            )?;
            return Err(PreflightWorkerError::RetryScheduled { reason, due_at });
        }
    };
    store.start(task_id, &attempt, now_ms)?;
    let record = store
        .get(task_id)?
        .ok_or(PreflightWorkerError::MissingAfterClaim)?;
    let output = match execute(&record, prepared) {
        Ok(output) => output,
        Err(error) => {
            store.fail_indeterminate(task_id, &attempt, "worker execution failed")?;
            return Err(PreflightWorkerError::Execution(error));
        }
    };
    let settled_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| PreflightWorkerError::TimeOverflow)?
        .as_millis();
    let settled_at = u64::try_from(settled_at).map_err(|_| PreflightWorkerError::TimeOverflow)?;
    store.settle(task_id, &attempt, settled_at)?;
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

/// Result of a preflight-aware worker attempt.
#[derive(Debug, thiserror::Error)]
pub enum PreflightWorkerError<PE: std::fmt::Debug, E: std::fmt::Debug> {
    /// Durable state transition failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The task disappeared after its lease was acquired.
    #[error("task disappeared after claim")]
    MissingAfterClaim,
    /// The lease deadline overflowed.
    #[error("worker lease deadline overflow")]
    TimeOverflow,
    /// Retry delays or the attempt limit are invalid.
    #[error("invalid preflight retry policy")]
    InvalidRetryPolicy,
    /// A transient failure was durably deferred until the given deadline.
    /// Retry was durably deferred until a backoff deadline.
    #[error("preflight retry scheduled for {due_at}: {reason:?}")]
    RetryScheduled {
        /// The side-effect-free preflight failure.
        reason: PE,
        /// Durable retry deadline in milliseconds since the epoch.
        due_at: u64,
    },
    /// Preflight rejected the task before execution started.
    #[error("preflight rejected task: {0:?}")]
    PreflightRejected(PE),
    /// The retry limit was reached before execution started.
    #[error("preflight retry limit reached: {0:?}")]
    PreflightRetriesExhausted(PE),
    /// Task execution failed after it had started and is now indeterminate.
    #[error("task execution failed: {0:?}")]
    Execution(E),
}
