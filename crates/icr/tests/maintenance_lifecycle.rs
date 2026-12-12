//! Durable task lifecycle: claiming, leases, fencing and restart recovery.
//!
//! The cases that matter are the adversarial ones: a stale worker must not
//! settle a newer attempt, and a restart must not silently retry work whose
//! external effects are unknown.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::maintenance::{TaskError, TaskState, TaskStore};

#[test]
fn a_duplicate_trigger_is_harmless() {
    let mut store = TaskStore::new();
    assert!(store.admit("task-1", None));
    assert!(!store.admit("task-1", None));
    assert_eq!(
        store.get("task-1").expect("exists").state,
        TaskState::Pending
    );
}

#[test]
fn one_attempt_owns_a_task_at_a_time() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    let first = store.claim("task-1", 0, 100).expect("claims");
    assert!(matches!(
        store.claim("task-1", 50, 200),
        Err(TaskError::NotClaimable(_))
    ));
    // The lease expires, and a new attempt may claim it.
    let second = store
        .claim("task-1", 100, 200)
        .expect("claims after expiry");
    assert_ne!(first, second);
}

#[test]
fn an_expired_worker_cannot_settle_a_newer_attempt() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    let stale = store.claim("task-1", 0, 10).expect("claims");
    let fresh = store.claim("task-1", 10, 20).expect("claims after expiry");
    assert!(matches!(
        store.settle("task-1", &stale, 10),
        Err(TaskError::StaleAttempt { .. })
    ));
    store.start("task-1", &fresh, 11).expect("starts");
    store.settle("task-1", &fresh, 12).expect("settles");
}

#[test]
fn a_lease_expires_before_it_can_be_started() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    let attempt = store.claim("task-1", 0, 10).expect("claims");
    assert!(matches!(
        store.start("task-1", &attempt, 10),
        Err(TaskError::LeaseExpired { .. })
    ));
}

#[test]
fn a_running_worker_cannot_settle_after_its_lease_expires() {
    let mut store = TaskStore::new();
    store.admit("task-late", None);
    let attempt = store.claim("task-late", 0, 10).expect("claims");
    store.start("task-late", &attempt, 1).expect("starts");
    assert!(matches!(
        store.settle("task-late", &attempt, 10),
        Err(TaskError::LeaseExpired { .. })
    ));
    assert_eq!(store.recover(10), vec!["task-late".to_owned()]);
    assert!(matches!(
        store.get("task-late").expect("exists").state,
        TaskState::Indeterminate { .. }
    ));
}

#[test]
fn a_restart_marks_unsettled_work_indeterminate_instead_of_retrying_it() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    store.admit("task-2", None);
    let running = store.claim("task-2", 0, 100).expect("claims");
    store.start("task-2", &running, 1).expect("starts");
    let recovered = store.recover(100);
    assert_eq!(recovered, vec!["task-2".to_owned()]);
    assert!(matches!(
        store.get("task-2").expect("exists").state,
        TaskState::Indeterminate { .. }
    ));
    // An indeterminate task is not silently claimable again.
    assert!(matches!(
        store.claim("task-2", 100, 200),
        Err(TaskError::NotClaimable(_))
    ));
    // A pending task is untouched.
    assert_eq!(
        store.get("task-1").expect("exists").state,
        TaskState::Pending
    );
}

#[test]
fn cancellation_is_terminal_for_claiming() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    store.cancel("task-1");
    assert!(matches!(
        store.claim("task-1", 0, 10),
        Err(TaskError::NotClaimable(_))
    ));
}

#[test]
fn only_a_claimed_preflight_can_schedule_a_retry() {
    let mut store = TaskStore::new();
    store.admit("retry-safe", None);
    let first = store.claim("retry-safe", 0, 100).expect("claim");
    store
        .schedule_retry("retry-safe", &first, 50)
        .expect("defer before execution");
    assert!(matches!(
        store.claim("retry-safe", 49, 200),
        Err(TaskError::NotClaimable(_))
    ));
    let second = store.claim("retry-safe", 50, 200).expect("retry due");
    assert_ne!(first, second);
    store.start("retry-safe", &second, 51).expect("start");
    assert!(matches!(
        store.schedule_retry("retry-safe", &second, 60),
        Err(TaskError::NotClaimable(_))
    ));
}
