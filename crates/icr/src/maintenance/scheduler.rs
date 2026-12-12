//! Persistent scheduler host loop with bounded concurrent workers.

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::{sync::watch, task::JoinSet};

use super::{
    SqliteTaskStore, StoreError, TaskRecord,
    worker::{PreflightDecision, RetryPolicy, run_one, run_one_with_preflight},
};

/// Why a scheduler loop stopped.
#[derive(Debug, thiserror::Error)]
pub enum SchedulerError {
    /// Durable task state failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// System clock is before the Unix epoch or timestamp conversion overflowed.
    #[error("system clock cannot produce a Unix timestamp")]
    Clock,
    /// Poll interval or worker concurrency is zero.
    #[error("scheduler interval and worker concurrency must be positive")]
    InvalidConfiguration,
    /// A worker task panicked or was cancelled.
    #[error("worker task failed to join")]
    Join,
}

/// Runs periodic admission and bounded worker execution until shutdown.
///
/// On startup, expired claims and unsettled running tasks become indeterminate.
/// Every poll admits at most the storage layer's configured bounded batch.
/// Execution failures are retained as running tasks and become indeterminate
/// during restart recovery; external effects are never retried blindly.
///
/// # Errors
/// Returns when persistence, clock access, or worker joining fails.
pub async fn run_scheduler<F, E>(
    store: SqliteTaskStore,
    poll_interval: Duration,
    lease_ms: u64,
    max_concurrency: usize,
    mut shutdown: watch::Receiver<bool>,
    execute: F,
) -> Result<(), SchedulerError>
where
    F: Fn(TaskRecord) -> Result<(), E> + Send + Sync + 'static,
    E: std::fmt::Debug + Send + 'static,
{
    if poll_interval.is_zero() || max_concurrency == 0 {
        return Err(SchedulerError::InvalidConfiguration);
    }
    let now = now_ms()?;
    store.recover(now)?;
    let execute = Arc::new(execute);
    let mut workers = JoinSet::new();
    let mut ticker = tokio::time::interval(poll_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() { break; }
            }
            _ = ticker.tick() => {
                let poll_time = now_ms()?;
                store.recover(poll_time)?;
                for id in store.enqueue_due(poll_time)? {
                    while workers.len() >= max_concurrency {
                        if workers.join_next().await.is_some_and(|result| result.is_err()) {
                            return Err(SchedulerError::Join);
                        }
                    }
                    let store = store.clone();
                    let execute = Arc::clone(&execute);
                    workers.spawn_blocking(move || {
                        // Capacity waits above can outlive the lease. Start the
                        // lease clock only after this worker has a slot.
                        let started_at = match now_ms() {
                            Ok(now) => now,
                            Err(error) => {
                                eprintln!("maintenance worker clock failed for task {id}: {error:?}");
                                return;
                            }
                        };
                        if let Err(error) = run_one(&store, &id, started_at, lease_ms, |record| {
                            execute(record.clone())
                        }) {
                            eprintln!("maintenance worker failed for task {id}: {error:?}");
                        }
                    });
                }
            }
        }
    }
    while let Some(result) = workers.join_next().await {
        if result.is_err() {
            return Err(SchedulerError::Join);
        }
    }
    store.recover(now_ms()?)?;
    Ok(())
}

/// Runs tasks through side-effect-free preflight before their execution stage.
///
/// Transient preflight failures are persisted with capped exponential backoff;
/// the durable queue re-enqueues them once due. Failures after the execution
/// callback starts become indeterminate and are never automatically retried.
///
/// # Errors
/// Returns when persistence, clock access, worker joining, or configuration fails.
#[allow(
    clippy::too_many_arguments,
    reason = "scheduler policy and callbacks are independently configurable runtime inputs"
)]
pub async fn run_scheduler_with_preflight<PF, F, P, PE, E>(
    store: SqliteTaskStore,
    poll_interval: Duration,
    lease_ms: u64,
    max_concurrency: usize,
    retry_policy: RetryPolicy,
    mut shutdown: watch::Receiver<bool>,
    preflight: PF,
    execute: F,
) -> Result<(), SchedulerError>
where
    PF: Fn(&TaskRecord) -> PreflightDecision<P, PE> + Send + Sync + 'static,
    F: Fn(TaskRecord, P) -> Result<(), E> + Send + Sync + 'static,
    P: Send + 'static,
    PE: std::fmt::Debug + Send + 'static,
    E: std::fmt::Debug + Send + 'static,
{
    if poll_interval.is_zero() || max_concurrency == 0 {
        return Err(SchedulerError::InvalidConfiguration);
    }
    let now = now_ms()?;
    store.recover(now)?;
    let preflight = Arc::new(preflight);
    let execute = Arc::new(execute);
    let mut workers = JoinSet::new();
    let mut ticker = tokio::time::interval(poll_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() { break; }
            }
            _ = ticker.tick() => {
                let poll_time = now_ms()?;
                store.recover(poll_time)?;
                for id in store.enqueue_due(poll_time)? {
                    while workers.len() >= max_concurrency {
                        if workers.join_next().await.is_some_and(|result| result.is_err()) {
                            return Err(SchedulerError::Join);
                        }
                    }
                    let store = store.clone();
                    let preflight = Arc::clone(&preflight);
                    let execute = Arc::clone(&execute);
                    workers.spawn_blocking(move || {
                        let started_at = match now_ms() {
                            Ok(now) => now,
                            Err(error) => {
                                eprintln!("maintenance worker clock failed for task {id}: {error:?}");
                                return;
                            }
                        };
                        if let Err(error) = run_one_with_preflight(
                            &store,
                            &id,
                            started_at,
                            lease_ms,
                            retry_policy,
                            |record| preflight(record),
                            |record, prepared| execute(record.clone(), prepared),
                        ) {
                            eprintln!("maintenance worker failed for task {id}: {error:?}");
                        }
                    });
                }
            }
        }
    }
    while let Some(result) = workers.join_next().await {
        if result.is_err() {
            return Err(SchedulerError::Join);
        }
    }
    store.recover(now_ms()?)?;
    Ok(())
}

fn now_ms() -> Result<u64, SchedulerError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| SchedulerError::Clock)?;
    u64::try_from(elapsed.as_millis()).map_err(|_| SchedulerError::Clock)
}
