//! Persistent scheduler host loop with bounded concurrent workers.

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::{sync::watch, task::JoinSet};

use super::{SqliteTaskStore, StoreError, TaskRecord, worker::run_one};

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
                let now = now_ms()?;
                for id in store.enqueue_due(now)? {
                    while workers.len() >= max_concurrency {
                        if workers.join_next().await.is_some_and(|result| result.is_err()) {
                            return Err(SchedulerError::Join);
                        }
                    }
                    let store = store.clone();
                    let execute = Arc::clone(&execute);
                    workers.spawn_blocking(move || {
                        let _ = run_one(&store, &id, now, lease_ms, |record| execute(record.clone()));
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
    Ok(())
}

fn now_ms() -> Result<u64, SchedulerError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| SchedulerError::Clock)?;
    u64::try_from(elapsed.as_millis()).map_err(|_| SchedulerError::Clock)
}
