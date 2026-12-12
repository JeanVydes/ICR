//! Safe, preflight-only retry scheduling for SQLite-backed tasks.

use super::{AttemptId, SqliteTaskStore, StoreError};

impl SqliteTaskStore {
    /// Fails a task whose preflight permanently rejected the input.
    ///
    /// # Errors
    /// Returns an error when storage fails or the claim is stale.
    pub fn fail_preflight(
        &self,
        id: &str,
        attempt: &AttemptId,
        reason: &str,
    ) -> Result<(), StoreError> {
        self.transition(id, |model| model.fail_preflight(id, attempt, reason))
    }

    /// Schedules a preflight-only retry using capped exponential backoff.
    /// Attempt zero waits `initial_delay_ms`; each later attempt doubles the
    /// delay up to `max_delay_ms`. This API only accepts a still-claimed task,
    /// so it cannot retry an execution whose external effects may have begun.
    ///
    /// Returns the durable retry deadline.
    ///
    /// # Errors
    /// Returns an error for invalid delay bounds, timestamp overflow, storage
    /// failure, or a claim that no longer owns the task.
    pub fn schedule_retry_with_backoff(
        &self,
        id: &str,
        attempt: &AttemptId,
        now: u64,
        initial_delay_ms: u64,
        max_delay_ms: u64,
    ) -> Result<u64, StoreError> {
        if initial_delay_ms == 0
            || max_delay_ms < initial_delay_ms
            || max_delay_ms > i64::MAX as u64
        {
            return Err(StoreError::InvalidInput("invalid retry backoff bounds"));
        }
        let mut delay = initial_delay_ms;
        for _ in 0..attempt.as_u64().min(64) {
            delay = delay.saturating_mul(2).min(max_delay_ms);
            if delay == max_delay_ms {
                break;
            }
        }
        let due_at = now.checked_add(delay).ok_or(StoreError::Overflow)?;
        self.schedule_retry(id, attempt, due_at)?;
        Ok(due_at)
    }
}
