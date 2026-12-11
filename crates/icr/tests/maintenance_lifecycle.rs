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
        store.settle("task-1", &stale),
        Err(TaskError::StaleAttempt { .. })
    ));
    store.start("task-1", &fresh, 11).expect("starts");
    store.settle("task-1", &fresh).expect("settles");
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
fn a_restart_marks_unsettled_work_indeterminate_instead_of_retrying_it() {
    let mut store = TaskStore::new();
    store.admit("task-1", None);
    store.admit("task-2", None);
    let running = store.claim("task-2", 0, 100).expect("claims");
    store.start("task-2", &running, 1).expect("starts");
    let recovered = store.recover(50);
    assert_eq!(recovered, vec!["task-2".to_owned()]);
    assert!(matches!(
        store.get("task-2").expect("exists").state,
        TaskState::Indeterminate { .. }
    ));
    // An indeterminate task is not silently claimable again.
    assert!(matches!(
        store.claim("task-2", 50, 200),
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
