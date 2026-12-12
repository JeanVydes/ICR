use std::{net::SocketAddr, path::PathBuf, process::Command, sync::Arc, time::Duration};

use crate::cli::CliError;
use crate::task_executor::TaskExecutorRegistry;

pub(crate) fn configure_schedule(
    database: &std::path::Path,
    id: &str,
    every_seconds: u64,
    base_revision: &str,
    registry: &std::path::Path,
    payload_path: &std::path::Path,
) -> Result<(), CliError> {
    if every_seconds == 0 {
        return Err(CliError::Argument(
            "schedule interval must be positive".to_owned(),
        ));
    }
    prepare_database_path(database)?;
    let base = base_revision
        .parse()
        .map_err(|_| CliError::Argument("invalid base revision".to_owned()))?;
    verify_repository_head(registry, base_revision)?;
    let payload: serde_json::Value = serde_json::from_slice(
        &std::fs::read(payload_path)
            .map_err(|error| CliError::Argument(format!("reading schedule payload: {error}")))?,
    )
    .map_err(|error| CliError::Argument(format!("invalid schedule payload JSON: {error}")))?;
    let interval_ms = every_seconds
        .checked_mul(1_000)
        .ok_or_else(|| CliError::Argument("schedule interval is too large".to_owned()))?;
    let store = icr::maintenance::SqliteTaskStore::open(database)?;
    store.upsert_schedule(&icr::maintenance::ScheduleRecord {
        id: id.to_owned(),
        interval_ms,
        next_due_ms: unix_millis()?,
        base: Some(base),
        enabled: true,
        payload: Some(payload),
    })?;
    println!("persistent schedule saved");
    Ok(())
}

pub(crate) fn enqueue_task(
    database: &std::path::Path,
    id: &str,
    revision: &str,
    registry: &std::path::Path,
    payload: serde_json::Value,
) -> Result<(), CliError> {
    prepare_database_path(database)?;
    let base = revision
        .parse()
        .map_err(|_| CliError::Argument("invalid base revision".to_owned()))?;
    verify_repository_head(registry, revision)?;
    let store = icr::maintenance::SqliteTaskStore::open(database)?;
    let admitted = store.admit_with_payload(id, Some(base), Some(payload))?;
    println!(
        "{}",
        if admitted {
            "durable task admitted"
        } else {
            "durable task was already admitted"
        }
    );
    Ok(())
}

pub(crate) async fn run_scheduler(
    database: PathBuf,
    poll_seconds: u64,
    lease_seconds: u64,
    workers: usize,
    executors: TaskExecutorRegistry,
) -> Result<(), CliError> {
    if poll_seconds == 0 || lease_seconds == 0 || workers == 0 {
        return Err(CliError::Argument(
            "poll interval, lease and worker count must be positive".to_owned(),
        ));
    }
    prepare_database_path(&database)?;
    let store = icr::maintenance::SqliteTaskStore::open(&database)?;
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let lease_ms = lease_seconds
        .checked_mul(1_000)
        .ok_or_else(|| CliError::Argument("lease is too large".to_owned()))?;
    let executors = Arc::new(executors);
    let preflight_executors = Arc::clone(&executors);
    let execute_executors = Arc::clone(&executors);
    let mut scheduler = tokio::spawn(icr::maintenance::scheduler::run_scheduler_with_preflight(
        store,
        Duration::from_secs(poll_seconds),
        lease_ms,
        workers,
        icr::maintenance::worker::RetryPolicy {
            initial_delay_ms: 1_000,
            max_delay_ms: 60_000,
            max_attempts: 5,
        },
        shutdown_rx,
        move |task| preflight_executors.preflight(task),
        move |task, prepared| execute_executors.execute(task, prepared),
    ));
    tokio::select! {
        result = &mut scheduler => result
            .map_err(|error| CliError::Argument(format!("scheduler task failed: {error}")))??,
        result = tokio::signal::ctrl_c() => {
            result.map_err(|error| CliError::Argument(format!("waiting for shutdown: {error}")))?;
            let _ = shutdown_tx.send(true);
            scheduler.await
                .map_err(|error| CliError::Argument(format!("scheduler task failed: {error}")))??;
        }
    }
    Ok(())
}

fn verify_repository_head(registry: &std::path::Path, expected: &str) -> Result<(), CliError> {
    let head = Command::new("git")
        .arg("-C")
        .arg(registry)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|_| CliError::Argument("could not resolve Registry repository HEAD".to_owned()))?;
    if !head.status.success() || String::from_utf8_lossy(&head.stdout).trim() != expected {
        return Err(CliError::Argument(
            "task base revision is stale; re-admit against current HEAD".to_owned(),
        ));
    }
    Ok(())
}

pub(crate) async fn serve_webhook(
    listen: SocketAddr,
    database: PathBuf,
    secret: String,
    allowed_repositories: Vec<String>,
    allowed_reviewers: Vec<String>,
) -> Result<(), CliError> {
    if secret.is_empty() {
        return Err(CliError::Argument(
            "GITHUB_WEBHOOK_SECRET is empty".to_owned(),
        ));
    }
    prepare_database_path(&database)?;
    icr::contribution::github_server::serve_github_webhooks(
        listen,
        database,
        secret.into_bytes(),
        allowed_repositories,
        allowed_reviewers,
    )
    .await
    .map_err(|error| CliError::Argument(format!("webhook listener failed: {error}")))
}

fn prepare_database_path(database: &std::path::Path) -> Result<(), CliError> {
    std::fs::create_dir_all(
        database
            .parent()
            .unwrap_or_else(|| std::path::Path::new(".")),
    )
    .map_err(|error| CliError::Argument(format!("creating database directory: {error}")))
}

fn unix_millis() -> Result<u64, CliError> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .ok_or_else(|| {
            CliError::Argument("system clock cannot produce a Unix timestamp".to_owned())
        })
}
