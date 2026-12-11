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

use icr::maintenance::{ScheduleRecord, SqliteTaskStore, scheduler::run_scheduler};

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
