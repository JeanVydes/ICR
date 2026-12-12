//! Task input collision and safe retry persistence checks.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::maintenance::{DeliveryAdmission, SqliteTaskStore, TaskError};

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
fn task_identity_reuse_requires_identical_base_and_payload() {
    let path = db_path("task-identity-conflict");
    let store = SqliteTaskStore::open(&path).expect("open");
    let base: icr::identity::RevisionId = "a".repeat(40).parse().expect("revision");
    let payload = serde_json::json!({"kind":"subq_live","scope":"chat"});
    assert!(
        store
            .admit_with_payload("same-task", Some(base.clone()), Some(payload.clone()))
            .expect("initial admission")
    );
    assert!(
        !store
            .admit_with_payload("same-task", Some(base.clone()), Some(payload))
            .expect("exact duplicate")
    );
    assert!(matches!(
        store.admit_with_payload(
            "same-task",
            Some(base.clone()),
            Some(serde_json::json!({"kind":"other"}))
        ),
        Err(icr::maintenance::StoreError::TaskIdentityConflict { .. })
    ));
    let fingerprint = [3_u8; 32];
    assert!(matches!(
        store.admit_delivery_with_payload(
            "delivery-collision",
            &fingerprint,
            "same-task",
            Some(base.clone()),
            Some(serde_json::json!({"kind":"webhook"}))
        ),
        Err(icr::maintenance::StoreError::TaskIdentityConflict { .. })
    ));
    assert_eq!(
        store
            .admit_delivery_with_payload(
                "delivery-collision",
                &fingerprint,
                "webhook-task",
                Some(base),
                Some(serde_json::json!({"kind":"webhook"}))
            )
            .expect("failed transaction did not consume delivery identity"),
        DeliveryAdmission::Admitted
    );
}

#[test]
fn safe_preflight_retry_survives_sqlite_restart() {
    let path = db_path("retry-restart");
    let store = SqliteTaskStore::open(&path).expect("open");
    assert!(store.admit("safe-retry", None).expect("admit"));
    let first = store.claim("safe-retry", 10, 100).expect("claim");
    store
        .schedule_retry("safe-retry", &first, 50)
        .expect("schedule safe retry");
    drop(store);
    let reopened = SqliteTaskStore::open(&path).expect("reopen");
    assert!(matches!(
        reopened.claim("safe-retry", 49, 100),
        Err(icr::maintenance::StoreError::Task(TaskError::NotClaimable(
            _
        )))
    ));
    assert!(reopened.claim("safe-retry", 50, 100).is_ok());
}
