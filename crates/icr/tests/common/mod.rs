//! Shared, fictitious fixtures for the dataset tests.
//!
//! Nothing here describes a real provider.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use std::{collections::BTreeMap, path::PathBuf};

use icr::evidence::{
    AssertionOutcome, AssertionRecord, EvidenceIndex, ObservationRecord, PublisherIdentity, Source,
    SourceLocation, SourceRevision, VerificationScope,
};

pub fn dataset_dir(name: &str) -> PathBuf {
    // Tests run in parallel threads of one process, so a name and a process id
    // are not unique: a counter keeps every call isolated.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    prune_once();
    ensure_cleanup();
    let dir = std::env::temp_dir().join(format!(
        "icr-dataset-{name}-{}-{serial}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("creates the dataset directory");
    // Remove it when this test binary exits, so a run does not leave fixtures
    // behind; a killed process is covered by the next run's pruning.
    if let Ok(mut directories) = REMAINING.lock() {
        directories.push(dir.clone());
    }
    dir
}

/// Fixture directories of this process, removed at exit.
static REMAINING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Removes this process's fixtures when the test binary ends.
struct Cleanup;

impl Drop for Cleanup {
    fn drop(&mut self) {
        let directories = match REMAINING.lock() {
            Ok(directories) => directories,
            // A test panicked while holding the lock; the paths are still
            // recorded, so their removal is attempted from the poisoned data.
            Err(poisoned) => poisoned.into_inner(),
        };
        for directory in directories.iter() {
            make_writable(directory);
            let _ = std::fs::remove_dir_all(directory);
        }
    }
}

/// Restores write permission below `directory`.
///
/// Publication tests deliberately create read-only files to inject failures,
/// so removal would otherwise fail on them. Only the owner's write bit is
/// restored, never world-writable access.
fn make_writable(directory: &std::path::Path) {
    let Ok(metadata) = std::fs::symlink_metadata(directory) else {
        return;
    };
    let is_dir = metadata.is_dir();
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = permissions.mode();
        permissions.set_mode(mode | 0o200);
    }
    #[cfg(not(unix))]
    {
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "the platform only exposes a readonly flag, and the directory is private to the test"
        )]
        permissions.set_readonly(false);
    }
    let _ = std::fs::set_permissions(directory, permissions);
    // Written without a let-chain: the declared MSRV (Rust 1.85) lacks them.
    if is_dir {
        if let Ok(entries) = std::fs::read_dir(directory) {
            for entry in entries.flatten() {
                make_writable(&entry.path());
            }
        }
    }
}

/// Installs [`Cleanup`] once per process.
fn ensure_cleanup() {
    static CLEANUP: std::sync::OnceLock<Cleanup> = std::sync::OnceLock::new();
    let _ = CLEANUP.get_or_init(|| Cleanup);
}

/// Removes fixture directories left by earlier runs, once per process.
///
/// A run cannot clean up after itself reliably (a test process may be killed),
/// so the next run prunes what is older than an hour: recent directories may
/// belong to a concurrent test binary, old ones cannot. This keeps repeated
/// runs from filling the disk, which they once did.
fn prune_once() {
    static PRUNED: std::sync::Once = std::sync::Once::new();
    PRUNED.call_once(|| {
        let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
            return;
        };
        let cutoff = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(60 * 60))
            .unwrap_or(std::time::UNIX_EPOCH);
        for entry in entries.flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with("icr-dataset-") {
                continue;
            }
            let old = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified < cutoff);
            if old {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    });
}

pub fn write(dir: &std::path::Path, relative: &str, value: &serde_json::Value) {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("creates a parent directory");
    }
    std::fs::write(&path, format!("{value:#}")).expect("writes a record");
}

pub fn evidence() -> serde_json::Value {
    serde_json::json!({
        "kind": "source",
        "revision": "example-cloud/docs-r1",
        "locator": { "kind": "section", "heading": "Models" }
    })
}

pub fn observation_evidence() -> serde_json::Value {
    serde_json::json!({
        "kind": "observation",
        "observation": "example-cloud/probe-1",
        "assertion": "stream-termination"
    })
}

pub fn evidence_index() -> EvidenceIndex {
    let source = Source {
        id: "example-cloud/docs".parse().expect("valid"),
        publisher: PublisherIdentity {
            name: "Example Cloud".to_owned(),
            url: None,
        },
        location: SourceLocation::Web {
            url: "https://docs.example.invalid/models"
                .parse()
                .expect("valid url"),
        },
    };
    let revision = SourceRevision {
        id: "example-cloud/docs-r1".parse().expect("valid"),
        source: source.id.clone(),
        retrieved_at: "2026-01-02T03:04:05Z".parse().expect("valid timestamp"),
        digest: "a".repeat(64).parse().expect("valid digest"),
        effective_url: "https://docs.example.invalid/models"
            .parse()
            .expect("valid url"),
        upstream_revision: None,
    };
    let observation = ObservationRecord {
        id: "example-cloud/probe-1".parse().expect("valid"),
        probe: "generation/stream".parse().expect("valid"),
        target: VerificationScope {
            provider: "example-cloud".parse().expect("valid"),
            model_id: Some("model-x-2026-01-01".parse().expect("valid")),
            surface: "example-cloud/chat".parse().expect("valid"),
        },
        observed_at: "2026-01-03T00:00:00Z".parse().expect("valid timestamp"),
        assertions: vec![AssertionRecord {
            id: "stream-termination".to_owned(),
            outcome: AssertionOutcome::Passed,
        }],
        artifacts: Vec::new(),
    };
    let mut sources = BTreeMap::new();
    sources.insert(source.id.clone(), source);
    let mut revisions = BTreeMap::new();
    revisions.insert(revision.id.clone(), revision);
    let mut observations = BTreeMap::new();
    observations.insert(observation.id.clone(), observation);
    EvidenceIndex {
        sources,
        revisions,
        observations,
    }
}

pub fn evidence_document() -> serde_json::Value {
    serde_json::to_value(evidence_index()).expect("serializes")
}

pub fn valid_dataset(dir: &std::path::Path) {
    records::write_manifest(dir);
    records::write_provider(dir);
    records::write_model(dir);
    records::write_surface(dir);
    records::write_offering(dir);
    records::write_contract(dir);
    write(dir, "evidence.json", &evidence_document());
}

pub mod diff;
pub mod integration;
pub mod records;

/// Writes a generated snapshot as ordinary files for verification tests.
#[allow(
    dead_code,
    reason = "shared helper is used by separate integration test binaries"
)]
pub fn write_snapshot(snapshot: &icr::publication::Snapshot, output: &std::path::Path) {
    std::fs::create_dir_all(output).expect("creates snapshot directory");
    for artifact in &snapshot.artifacts {
        let path = output.join(artifact.path());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("creates artifact directory");
        }
        std::fs::write(path, artifact.bytes()).expect("writes snapshot artifact");
    }
}
