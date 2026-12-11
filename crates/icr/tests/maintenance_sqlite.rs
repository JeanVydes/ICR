//! Restart, scheduling and concurrency checks for durable task state.

use std::{
    sync::{Arc, Barrier},
    thread,
};

use icr::maintenance::{DeliveryAdmission, ScheduleRecord, SqliteTaskStore, TaskError, TaskState};

fn db_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "icr-{tag}-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |v| v.as_nanos())
    ))
}

#[test]
fn leases_survive_reopen_and_fence_stale_workers() {
    let path = db_path("lease-restart");
    let store = SqliteTaskStore::open(&path).expect("open");
    assert!(store.admit("task-1", None).expect("admit"));
    let first = store.claim("task-1", 10, 20).expect("claim");
    drop(store);
    let reopened = SqliteTaskStore::open(&path).expect("reopen");
    assert!(matches!(
        reopened.start("task-1", &first, 21),
        Err(icr::maintenance::StoreError::Task(
            TaskError::LeaseExpired { .. }
        ))
    ));
    let second = reopened
        .claim("task-1", 21, 40)
        .expect("expired lease reclaimed");
    assert!(second.as_u64() > first.as_u64());
    assert!(matches!(
        reopened.start("task-1", &first, 22),
        Err(icr::maintenance::StoreError::Task(
            TaskError::StaleAttempt { .. }
        ))
    ));
    reopened
        .start("task-1", &second, 22)
        .expect("current owner starts");
    drop(reopened);
    let recovered = SqliteTaskStore::open(&path).expect("reopen for recovery");
    assert_eq!(recovered.recover(23).expect("recover"), vec!["task-1"]);
    assert!(matches!(
        recovered
            .get("task-1")
            .expect("read")
            .expect("record")
            .state,
        TaskState::Indeterminate { .. }
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn competing_process_connections_have_one_lease_owner() {
    let path = db_path("lease-race");
    SqliteTaskStore::open(&path)
        .expect("open")
        .admit("task", None)
        .expect("admit");
    let barrier = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let store = SqliteTaskStore::open(path).expect("open worker store");
                barrier.wait();
                store.claim("task", 1, 100).is_ok()
            })
        })
        .collect();
    let successes = handles
        .into_iter()
        .map(|handle| handle.join().expect("worker join"))
        .filter(|claimed| *claimed)
        .count();
    assert_eq!(successes, 1);
    let _ = std::fs::remove_file(path);
}

#[test]
fn due_schedule_ticks_are_durable_and_idempotent() {
    let path = db_path("schedule");
    let store = SqliteTaskStore::open(&path).expect("open");
    store
        .upsert_schedule(&ScheduleRecord {
            id: "weekly".to_owned(),
            interval_ms: 10,
            next_due_ms: 10,
            base: None,
            enabled: true,
        })
        .expect("schedule");
    assert_eq!(
        store.enqueue_due(35).expect("enqueue"),
        vec![
            "schedule:weekly:10",
            "schedule:weekly:20",
            "schedule:weekly:30"
        ]
    );
    drop(store);
    let reopened = SqliteTaskStore::open(&path).expect("reopen");
    assert_eq!(
        reopened.enqueue_due(35).expect("repeat poll"),
        Vec::<String>::new()
    );
    assert_eq!(
        reopened
            .get("schedule:weekly:20")
            .expect("read")
            .expect("task")
            .next_attempt,
        0
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn webhook_delivery_and_task_admission_are_one_idempotent_operation() {
    let path = db_path("webhook-admission");
    let store = SqliteTaskStore::open(&path).expect("open");
    let fingerprint = [7_u8; 32];
    assert_eq!(
        store
            .admit_delivery("delivery-1", &fingerprint, "webhook:delivery-1", None)
            .expect("admit"),
        DeliveryAdmission::Admitted
    );
    assert_eq!(
        store
            .admit_delivery("delivery-1", &fingerprint, "webhook:delivery-1", None)
            .expect("repeat"),
        DeliveryAdmission::Duplicate
    );
    assert_eq!(
        store
            .admit_delivery("delivery-1", &[8_u8; 32], "webhook:delivery-1", None)
            .expect("conflict"),
        DeliveryAdmission::Conflict
    );
    assert!(store.get("webhook:delivery-1").expect("read").is_some());
    let _ = std::fs::remove_file(path);
}
