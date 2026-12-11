//! Durable operational state and worker scheduling for maintenance tasks.

mod model;
pub mod scheduler;
mod sqlite;
pub mod worker;

pub use model::{AttemptId, TaskError, TaskRecord, TaskState, TaskStore};
pub use sqlite::{DeliveryAdmission, ScheduleRecord, SqliteTaskStore, StoreError};
