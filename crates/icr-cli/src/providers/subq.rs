//! `SubQ`'s provider-specific live research task adapter.

use std::{path::PathBuf, process::Command};

use icr::maintenance::{TaskRecord, worker::PreflightDecision};

use crate::task_executor::TaskExecutor;

mod capabilities;
pub(crate) mod probe;
pub(crate) mod probe_live;
pub(crate) mod proposal;
mod records;

const KIND: &str = "subq_live";

/// Builds the durable task payload understood by this provider adapter.
pub(crate) fn research_payload() -> serde_json::Value {
    serde_json::json!({"kind":KIND,"scope":"subq-savant-1.4"})
}

/// Bounded `SubQ` executor registered by the CLI host.
pub(crate) struct SubqResearchExecutor {
    registry: PathBuf,
    database: PathBuf,
    output_dir: PathBuf,
}

impl SubqResearchExecutor {
    /// Creates an executor from explicit host-controlled paths.
    pub(crate) fn new(registry: PathBuf, database: PathBuf, output_dir: PathBuf) -> Self {
        Self {
            registry,
            database,
            output_dir,
        }
    }
}

impl TaskExecutor for SubqResearchExecutor {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn preflight(&self, task: &TaskRecord) -> PreflightDecision<Vec<u8>, String> {
        let Some(base) = task.base.as_ref() else {
            return PreflightDecision::Reject("task has no base revision".to_owned());
        };
        let head = match Command::new("git")
            .arg("-C")
            .arg(&self.registry)
            .args(["rev-parse", "HEAD"])
            .output()
        {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_owned()
            }
            _ => {
                return PreflightDecision::Retry(
                    "Registry HEAD check is temporarily unavailable".to_owned(),
                );
            }
        };
        if head != base.to_string() {
            return PreflightDecision::Reject(
                "task base revision is stale; re-admit against current HEAD".to_owned(),
            );
        }
        let token = match std::env::var("SUBQ_API_KEY") {
            Ok(token) if !token.trim().is_empty() => token,
            Ok(_) => {
                return PreflightDecision::Reject("SUBQ_API_KEY is empty".to_owned());
            }
            Err(_) => {
                return PreflightDecision::Retry(
                    "SUBQ_API_KEY is not available to the scheduler process".to_owned(),
                );
            }
        };
        PreflightDecision::Ready(token.into_bytes())
    }

    fn execute(&self, task: TaskRecord, context: Vec<u8>) -> Result<(), String> {
        let token = String::from_utf8(context)
            .map_err(|_| "prepared provider credential is malformed".to_owned())?;
        let revision = task
            .base
            .ok_or_else(|| "scheduled task has no base revision".to_owned())?;
        let digest = icr::canonical::canonical_digest(&serde_json::Value::String(task.id.clone()))
            .map_err(|error| error.to_string())?
            .to_hex();
        crate::providers::subq::probe::execute_research_with_token(
            &self.database,
            &self.registry,
            &token,
            &self.output_dir.join(format!("{digest}.json")),
            &revision.to_string(),
            &task.id,
        )
    }
}
