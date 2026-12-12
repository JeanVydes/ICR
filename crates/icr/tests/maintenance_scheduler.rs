//! Live scheduler polling and bounded task execution tests.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "integration test setup fails fast on invalid local fixtures"
)]

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use icr::maintenance::{
    ScheduleRecord, SqliteTaskStore, TaskState,
    scheduler::{run_scheduler, run_scheduler_with_preflight},
    worker::{
        PreflightDecision, PreflightWorkerError, RetryPolicy, run_one, run_one_with_preflight,
    },
};

#[tokio::test]
async fn scheduler_recovers_and_executes_due_work_until_shutdown() {
    let path = std::env::temp_dir().join(format!("icr-scheduler-{}.sqlite", std::process::id()));
    let store = SqliteTaskStore::open(&path).expect("open database");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let now = u64::try_from(now).expect("timestamp");
    store
        .upsert_schedule(&ScheduleRecord {
            id: "integration-test".to_owned(),
            interval_ms: 60_000,
            next_due_ms: now,
            base: None,
            enabled: true,
            payload: None,
        })
        .expect("schedule");
    let processed = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&processed);
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_scheduler(
        store,
        Duration::from_millis(20),
        5_000,
        2,
        shutdown_rx,
        move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
            Ok::<(), &'static str>(())
        },
    ));
    tokio::time::timeout(Duration::from_secs(2), async {
        while processed.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("scheduled task ran");
    shutdown_tx.send(true).expect("shutdown signal");
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("scheduler stops")
        .expect("join")
        .expect("scheduler result");
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn scheduler_executes_durable_preflight_retry_after_restart() {
    let path = std::env::temp_dir().join(format!(
        "icr-scheduler-retry-restart-{}.sqlite",
        std::process::id()
    ));
    let store = SqliteTaskStore::open(&path).expect("open database");
    store.admit("preflight-task", None).expect("admit");
    let first = run_one_with_preflight(
        &store,
        "preflight-task",
        10,
        100,
        RetryPolicy {
            initial_delay_ms: 5,
            max_delay_ms: 20,
            max_attempts: 3,
        },
        |_| PreflightDecision::<(), _>::Retry("dependency unavailable"),
        |_, ()| Ok::<(), &'static str>(()),
    );
    assert!(matches!(
        first,
        Err(PreflightWorkerError::RetryScheduled { due_at: 15, .. })
    ));
    drop(store);

    let reopened = SqliteTaskStore::open(&path).expect("restart task store");
    let executed = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&executed);
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_scheduler_with_preflight(
        reopened,
        Duration::from_millis(10),
        5_000,
        1,
        RetryPolicy {
            initial_delay_ms: 5,
            max_delay_ms: 20,
            max_attempts: 3,
        },
        shutdown_rx,
        |_| PreflightDecision::<(), &'static str>::Ready(()),
        move |_, ()| {
            seen.fetch_add(1, Ordering::SeqCst);
            Ok::<(), &'static str>(())
        },
    ));
    tokio::time::timeout(Duration::from_secs(2), async {
        while executed.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("durable retry executed");
    shutdown_tx.send(true).expect("shutdown signal");
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("scheduler stops")
        .expect("join")
        .expect("scheduler result");
    let _ = std::fs::remove_file(path);
}

#[test]
fn preflight_retry_limit_fails_before_execution_and_started_errors_stay_indeterminate() {
    let path = std::env::temp_dir().join(format!(
        "icr-worker-preflight-safety-{}.sqlite",
        std::process::id()
    ));
    let store = SqliteTaskStore::open(&path).expect("open database");
    store
        .admit("exhausted", None)
        .expect("admit exhausted task");
    let exhausted = run_one_with_preflight(
        &store,
        "exhausted",
        10,
        100,
        RetryPolicy {
            initial_delay_ms: 5,
            max_delay_ms: 10,
            max_attempts: 1,
        },
        |_| PreflightDecision::<(), _>::Retry("still unavailable"),
        |_, ()| Ok::<(), &'static str>(()),
    );
    assert!(matches!(
        exhausted,
        Err(PreflightWorkerError::PreflightRetriesExhausted(_))
    ));
    assert!(matches!(
        store.get("exhausted").expect("read").expect("task").state,
        TaskState::Failed { .. }
    ));

    store.admit("started", None).expect("admit started task");
    let started = run_one_with_preflight(
        &store,
        "started",
        10,
        100,
        RetryPolicy {
            initial_delay_ms: 5,
            max_delay_ms: 10,
            max_attempts: 3,
        },
        |_| PreflightDecision::<(), &'static str>::Ready(()),
        |_, ()| Err::<(), _>("effect outcome uncertain"),
    );
    assert!(matches!(started, Err(PreflightWorkerError::Execution(_))));
    assert!(matches!(
        store.get("started").expect("read").expect("task").state,
        TaskState::Indeterminate { .. }
    ));
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn scheduler_starts_each_lease_after_waiting_for_worker_capacity() {
    let path = std::env::temp_dir().join(format!(
        "icr-scheduler-lease-start-{}.sqlite",
        std::process::id()
    ));
    let store = SqliteTaskStore::open(&path).expect("open database");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let now = u64::try_from(now).expect("timestamp");
    for id in ["a-slow", "b-fast"] {
        store
            .upsert_schedule(&ScheduleRecord {
                id: id.to_owned(),
                interval_ms: 60_000,
                next_due_ms: now,
                base: None,
                enabled: true,
                payload: None,
            })
            .expect("schedule");
    }
    let second_ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let second_lease_was_live = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ran = Arc::clone(&second_ran);
    let lease_live = Arc::clone(&second_lease_was_live);
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_scheduler(
        store,
        Duration::from_millis(10),
        150,
        1,
        shutdown_rx,
        move |record| {
            if record.id.starts_with("schedule:a-slow:") {
                std::thread::sleep(Duration::from_millis(250));
            } else if record.id.starts_with("schedule:b-fast:") {
                let expires_at = match record.state {
                    TaskState::Running { expires_at, .. } => expires_at,
                    _ => 0,
                };
                let wall_now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .expect("clock")
                    .as_millis();
                let wall_now = u64::try_from(wall_now).expect("timestamp");
                lease_live.store(expires_at > wall_now, Ordering::SeqCst);
                ran.store(true, Ordering::SeqCst);
            }
            Ok::<(), &'static str>(())
        },
    ));
    tokio::time::timeout(Duration::from_secs(3), async {
        while !second_ran.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("second scheduled task ran");
    shutdown_tx.send(true).expect("shutdown signal");
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("scheduler stops")
        .expect("join")
        .expect("scheduler result");
    assert!(second_lease_was_live.load(Ordering::SeqCst));
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_failed_worker_is_settled_as_indeterminate() {
    let path =
        std::env::temp_dir().join(format!("icr-worker-failure-{}.sqlite", std::process::id()));
    let store = SqliteTaskStore::open(&path).expect("open database");
    store.admit("failed-task", None).expect("admit");
    let result = run_one(&store, "failed-task", 10, 100, |_| {
        Err::<(), _>("probe result cannot be determined")
    });
    assert!(result.is_err());
    assert!(matches!(
        store.get("failed-task").expect("read").expect("task").state,
        TaskState::Indeterminate { .. }
    ));
    let _ = std::fs::remove_file(path);
}
