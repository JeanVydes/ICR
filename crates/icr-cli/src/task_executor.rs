//! Provider-neutral dispatch for durable task execution.

use std::{collections::BTreeMap, sync::Arc};

use icr::maintenance::{TaskRecord, worker::PreflightDecision};

/// Opaque in-memory state produced by preflight and consumed by one executor.
pub(crate) struct PreparedTask {
    kind: String,
    context: Vec<u8>,
}

/// A registered durable task implementation.
pub(crate) trait TaskExecutor: Send + Sync + 'static {
    /// Stable task kind stored in the durable payload.
    fn kind(&self) -> &'static str;

    /// Checks durable inputs and prepares bounded execution state.
    fn preflight(&self, task: &TaskRecord) -> PreflightDecision<Vec<u8>, String>;

    /// Executes the task using state produced by its successful preflight.
    fn execute(&self, task: TaskRecord, context: Vec<u8>) -> Result<(), String>;
}

/// Dispatches work by durable task kind without embedding provider contracts.
#[derive(Default)]
pub(crate) struct TaskExecutorRegistry {
    executors: BTreeMap<String, Arc<dyn TaskExecutor>>,
}

impl TaskExecutorRegistry {
    /// Registers one implementation for a stable task kind.
    pub(crate) fn register(&mut self, executor: impl TaskExecutor) {
        self.executors
            .insert(executor.kind().to_owned(), Arc::new(executor));
    }

    /// Selects a registered implementation and performs its preflight.
    pub(crate) fn preflight(&self, task: &TaskRecord) -> PreflightDecision<PreparedTask, String> {
        let Some(kind) = task
            .payload
            .as_ref()
            .and_then(|payload| payload.get("kind"))
            .and_then(serde_json::Value::as_str)
        else {
            return PreflightDecision::Reject("task payload has no executor kind".to_owned());
        };
        let Some(executor) = self.executors.get(kind) else {
            return PreflightDecision::Reject("task executor is not registered".to_owned());
        };
        match executor.preflight(task) {
            PreflightDecision::Ready(context) => PreflightDecision::Ready(PreparedTask {
                kind: kind.to_owned(),
                context,
            }),
            PreflightDecision::Retry(reason) => PreflightDecision::Retry(reason),
            PreflightDecision::Reject(reason) => PreflightDecision::Reject(reason),
        }
    }

    /// Executes a task through the same implementation that prepared it.
    pub(crate) fn execute(&self, task: TaskRecord, prepared: PreparedTask) -> Result<(), String> {
        let Some(executor) = self.executors.get(&prepared.kind) else {
            return Err("prepared task executor is no longer registered".to_owned());
        };
        executor.execute(task, prepared.context)
    }
}

#[cfg(test)]
mod tests {
    use super::{TaskExecutor, TaskExecutorRegistry};
    use icr::maintenance::{TaskRecord, TaskState, worker::PreflightDecision};

    struct FixtureExecutor;

    impl TaskExecutor for FixtureExecutor {
        fn kind(&self) -> &'static str {
            "fixture"
        }

        fn preflight(&self, _task: &TaskRecord) -> PreflightDecision<Vec<u8>, String> {
            PreflightDecision::Ready(b"prepared".to_vec())
        }

        fn execute(&self, task: TaskRecord, context: Vec<u8>) -> Result<(), String> {
            if task.id == "fixture-task" && context == b"prepared" {
                Ok(())
            } else {
                Err("fixture executor received the wrong context".to_owned())
            }
        }
    }

    fn task(kind: &str) -> TaskRecord {
        TaskRecord {
            id: "fixture-task".to_owned(),
            state: TaskState::Pending,
            next_attempt: 0,
            base: None,
            payload: Some(serde_json::json!({"kind":kind})),
        }
    }

    #[test]
    fn registry_preflights_and_executes_the_selected_kind() {
        let mut registry = TaskExecutorRegistry::default();
        registry.register(FixtureExecutor);
        let task = task("fixture");
        let prepared = match registry.preflight(&task) {
            PreflightDecision::Ready(prepared) => Some(prepared),
            PreflightDecision::Retry(_) | PreflightDecision::Reject(_) => None,
        };
        assert!(prepared.is_some());
        if let Some(prepared) = prepared {
            assert!(registry.execute(task, prepared).is_ok());
        }
    }

    #[test]
    fn unknown_task_kind_is_rejected_before_execution() {
        let registry = TaskExecutorRegistry::default();
        assert!(matches!(
            registry.preflight(&task("missing")),
            PreflightDecision::Reject(_)
        ));
    }
}
