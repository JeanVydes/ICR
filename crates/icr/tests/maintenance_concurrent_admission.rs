//! Concurrent proposal admission must bind one identity to one content digest.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::maintenance::{DeliveryAdmission, SqliteTaskStore};
use std::sync::{Arc, Barrier};

fn db_path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "icr-proposal-race-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |value| value.as_nanos())
    ))
}

#[test]
fn concurrent_proposal_admission_has_one_winner_and_exact_replays() {
    const WORKERS: usize = 8;
    let path = db_path();
    let store = SqliteTaskStore::open(&path).expect("open task store");
    let barrier = Arc::new(Barrier::new(WORKERS));
    let revision: icr::identity::RevisionId = "a".repeat(40).parse().expect("valid revision");
    let mut threads = Vec::new();
    for _ in 0..WORKERS {
        let store = store.clone();
        let barrier = Arc::clone(&barrier);
        let revision = revision.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            store
                .admit_proposal(
                    "research/subq-run",
                    &"1".repeat(64),
                    &revision,
                    &"2".repeat(64),
                )
                .expect("atomic proposal admission")
        }));
    }
    let mut admitted = 0;
    let mut duplicates = 0;
    for thread in threads {
        match thread.join().expect("admission worker") {
            DeliveryAdmission::Admitted => admitted += 1,
            DeliveryAdmission::Duplicate => duplicates += 1,
            DeliveryAdmission::Conflict => panic!("identical proposals conflicted"),
        }
    }
    assert_eq!(admitted, 1);
    assert_eq!(duplicates, WORKERS - 1);
    assert!(
        store
            .candidate_was_admitted(&revision, &"2".repeat(64))
            .expect("candidate binding")
    );
    drop(store);
    let _ = std::fs::remove_file(path);
}
