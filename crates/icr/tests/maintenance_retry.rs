//! Durable retries are limited to preflight failures and survive restarts.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "integration test setup fails fast on invalid local fixtures"
)]

use icr::maintenance::SqliteTaskStore;

fn db_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "icr-{tag}-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |value| value.as_nanos())
    ))
}

#[test]
fn preflight_retry_backoff_is_due_after_sqlite_restart() {
    let path = db_path("retry-due-restart");
    let store = SqliteTaskStore::open(&path).expect("open");
    store.admit("preflight-retry", None).expect("admit");
    let attempt = store.claim("preflight-retry", 10, 40).expect("claim");
    let due_at = store
        .schedule_retry_with_backoff("preflight-retry", &attempt, 10, 20, 80)
        .expect("schedule safe retry");
    assert_eq!(due_at, 30);
    assert_eq!(
        store.enqueue_due(29).expect("not due"),
        Vec::<String>::new()
    );
    drop(store);

    let reopened = SqliteTaskStore::open(&path).expect("reopen");
    assert_eq!(
        reopened.enqueue_due(30).expect("retry due"),
        vec!["preflight-retry"]
    );
    let second = reopened
        .claim("preflight-retry", 30, 60)
        .expect("atomically claim due retry");
    assert_eq!(second.as_u64(), attempt.as_u64() + 1);
    assert_eq!(
        reopened.enqueue_due(30).expect("already claimed"),
        Vec::<String>::new()
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn preflight_retry_backoff_doubles_and_caps_by_attempt_number() {
    let path = db_path("retry-backoff");
    let store = SqliteTaskStore::open(&path).expect("open");
    store.admit("retry-backoff", None).expect("admit");
    let first = store.claim("retry-backoff", 0, 100).expect("first claim");
    let first_due = store
        .schedule_retry_with_backoff("retry-backoff", &first, 0, 10, 25)
        .expect("first backoff");
    assert_eq!(first_due, 10);
    let second = store.claim("retry-backoff", 10, 100).expect("second claim");
    let second_due = store
        .schedule_retry_with_backoff("retry-backoff", &second, 10, 10, 25)
        .expect("second backoff");
    assert_eq!(second_due, 30);
    let third = store.claim("retry-backoff", 30, 100).expect("third claim");
    let third_due = store
        .schedule_retry_with_backoff("retry-backoff", &third, 30, 10, 25)
        .expect("capped backoff");
    assert_eq!(third_due, 55);
    let _ = std::fs::remove_file(path);
}
