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
    assert_eq!(
        recovered
            .recover(39)
            .expect("live task survives another process startup"),
        Vec::<String>::new()
    );
    assert!(matches!(
        recovered
            .get("task-1")
            .expect("read")
            .expect("record")
            .state,
        TaskState::Running { .. }
    ));
    assert_eq!(
        recovered.recover(41).expect("expired task recovered"),
        vec!["task-1"]
    );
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
            payload: None,
        })
        .expect("schedule");
    let due = store.enqueue_due(35).expect("enqueue");
    assert_eq!(
        due,
        vec![
            "schedule:weekly:10",
            "schedule:weekly:20",
            "schedule:weekly:30"
        ]
    );
    for task_id in due {
        store.claim(&task_id, 35, 100).expect("claim queued work");
    }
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
        1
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

#[test]
fn proposal_identity_is_durably_bound_to_its_fingerprint_and_candidate() {
    let path = db_path("proposal-admission");
    let store = SqliteTaskStore::open(&path).expect("open");
    let revision = "a".repeat(40).parse().expect("revision");
    assert_eq!(
        store
            .admit_proposal(
                "example/proposal",
                &"1".repeat(64),
                &revision,
                &"2".repeat(64)
            )
            .expect("first admission"),
        DeliveryAdmission::Admitted
    );
    assert_eq!(
        store
            .admit_proposal(
                "example/proposal",
                &"1".repeat(64),
                &revision,
                &"2".repeat(64)
            )
            .expect("duplicate"),
        DeliveryAdmission::Duplicate
    );
    assert!(
        store
            .candidate_was_admitted(&revision, &"2".repeat(64))
            .expect("candidate admission lookup")
    );
    assert!(
        !store
            .candidate_was_admitted(&"b".repeat(40).parse().expect("revision"), &"2".repeat(64))
            .expect("different base lookup")
    );
    assert_eq!(
        store
            .admit_proposal(
                "example/proposal",
                &"3".repeat(64),
                &revision,
                &"2".repeat(64)
            )
            .expect("conflict"),
        DeliveryAdmission::Conflict
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn github_candidate_ref_is_bound_to_exact_commits_and_candidate() {
    let path = db_path("github-candidate-ref");
    let store = SqliteTaskStore::open(&path).expect("open");
    let revision = "a".repeat(40).parse().expect("revision");
    let digest = "2".repeat(64);
    store
        .admit_proposal("example/pr-candidate", &"1".repeat(64), &revision, &digest)
        .expect("admit proposal candidate");
    assert_eq!(
        store
            .admit_candidate_ref(
                "example/registry",
                &format!("icr/candidate-{digest}"),
                &"b".repeat(40),
                &"a".repeat(40),
                &revision,
                &digest,
            )
            .expect("admit ref"),
        DeliveryAdmission::Admitted
    );
    assert!(
        store
            .candidate_ref_matches(
                "example/registry",
                &"b".repeat(40),
                &"a".repeat(40),
                &revision,
                &digest,
            )
            .expect("match exact ref")
    );
    assert!(
        !store
            .candidate_ref_matches(
                "example/registry",
                &"c".repeat(40),
                &"a".repeat(40),
                &revision,
                &digest,
            )
            .expect("reject different head")
    );
    let _ = std::fs::remove_file(path);
}
