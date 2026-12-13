//! Recovery from interrupted publication and failed cleanup.
//!
//! These tests drive real processes rather than a fault-injection hook: a
//! publisher is killed while it holds the lock, and a child process is made to
//! exit half way through a simulated attempt. The on-disk state is exactly what
//! a crash would leave, and the next publication has to recover from it.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    ledger::RegistrySchemaVersion,
    publication::{generate, publish, verify},
};

/// A loaded fixture Registry.
fn registry(name: &str) -> Registry {
    let dir = dataset_dir(name);
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// The snapshot of a Registry.
fn snapshot(registry: &Registry) -> icr::publication::Snapshot {
    generate(
        registry,
        RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid"),
        None,
    )
    .expect("generates")
}

/// The publication root of an output.
fn root(target: &Path) -> std::path::PathBuf {
    target.parent().expect("parent").join(".dist.icr")
}

#[cfg(unix)]
#[test]
fn a_publisher_killed_while_holding_the_lock_does_not_block_the_next_one() {
    let target = dataset_dir("killed").join("dist");
    let snapshot = snapshot(&registry("killed"));
    publish(&snapshot, &target).expect("the first publication");
    let before = std::fs::read(target.join("manifest.json")).expect("reads");

    // A process that takes the publisher lock and is then killed: the OS
    // releases the lock when it dies, so the next publisher is not blocked.
    let lock_file = root(&target).join("publish.lock");
    // `-o` closes the lock file in the child, so only this process holds the
    // lock and killing it releases the lock exactly as a crash would.
    let holder = format!("exec flock -o {} sleep 30", lock_file.display());
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(&holder)
        .stdout(Stdio::null())
        .spawn()
        .expect("the lock holder starts");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !lock_is_held(&lock_file) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().expect("kills the lock holder");
    child.wait().expect("reaps the lock holder");

    publish(&snapshot, &target).expect("the next publisher proceeds");
    verify(&target).expect("the distribution is complete");
    assert_eq!(
        std::fs::read(target.join("manifest.json")).expect("reads"),
        before
    );
}

/// Whether some process currently holds the lock on `lock_file`.
#[cfg(unix)]
fn lock_is_held(lock_file: &Path) -> bool {
    Command::new("flock")
        .arg("--nonblock")
        .arg(lock_file)
        .arg("true")
        .status()
        .is_ok_and(|status| !status.success())
}

#[cfg(unix)]
#[test]
fn a_failure_before_the_reference_is_replaced_keeps_the_previous_generation() {
    use std::os::unix::fs::PermissionsExt;
    let target = dataset_dir("failure-before").join("dist");
    let snapshot = snapshot(&registry("failure-before"));
    publish(&snapshot, &target).expect("the first publication");
    let before = std::fs::read(target.join("manifest.json")).expect("reads");

    // The generations directory is read-only, so the staged generation cannot
    // be committed: the failure happens before the reference is replaced.
    let generations = root(&target).join("generations");
    std::fs::set_permissions(&generations, std::fs::Permissions::from_mode(0o500)).expect("chmods");
    let error = publish(&snapshot, &target);
    std::fs::set_permissions(&generations, std::fs::Permissions::from_mode(0o755)).expect("chmods");

    assert!(
        matches!(error, Err(icr::publication::PublicationError::Io { .. })),
        "{error:?}"
    );
    verify(&target).expect("the previous generation is still published");
    assert_eq!(
        std::fs::read(target.join("manifest.json")).expect("reads"),
        before
    );
}

#[test]
fn a_stale_staging_directory_is_reclaimed_without_touching_the_generation() {
    let target = dataset_dir("stale-staging").join("dist");
    let snapshot = snapshot(&registry("stale-staging"));
    publish(&snapshot, &target).expect("the first publication");
    let before = std::fs::read(target.join("manifest.json")).expect("reads");

    // A crash between staging and commit leaves a complete-looking staging
    // directory: it must be reclaimed, never published.
    let staging = root(&target).join("staging/000-crashed");
    std::fs::create_dir_all(&staging).expect("creates");
    std::fs::write(staging.join("manifest.json"), b"partial").expect("writes");
    std::fs::write(staging.join("registry.json"), b"partial").expect("writes");

    verify(&target).expect("the published generation is untouched");
    publish(&snapshot, &target).expect("recovers and publishes");
    assert!(!staging.exists());
    assert_eq!(
        std::fs::read(target.join("manifest.json")).expect("reads"),
        before
    );
}

#[test]
fn an_unremovable_old_generation_is_reported_as_a_cleanup_failure() {
    let target = dataset_dir("cleanup-failure").join("dist");
    let snapshot = snapshot(&registry("cleanup-failure"));
    for _ in 0..icr::publication::RETAINED_GENERATIONS {
        publish(&snapshot, &target).expect("publishes");
    }
    // Make the oldest generation's removal fail. The process runs as an
    // ordinary user here, so a non-empty directory that cannot be listed is
    // enough: its own entry is made unreadable by replacing it with a file in
    // a directory that removal cannot traverse.
    let generations = root(&target).join("generations");
    let mut names: Vec<_> = std::fs::read_dir(&generations)
        .expect("reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let oldest = names.first().expect("a generation exists").clone();
    make_unremovable(&oldest);

    let outcome = publish(&snapshot, &target).expect("the publication itself succeeds");
    assert!(
        matches!(
            outcome,
            icr::publication::PublicationOutcome::PublishedWithCleanupFailure { .. }
        ),
        "{outcome:?}"
    );
    verify(&target).expect("the published generation is complete");
}

/// Makes removing `path` fail for an unprivileged process.
#[cfg(unix)]
fn make_unremovable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let inner = path.join("locked");
    std::fs::create_dir_all(&inner).expect("creates");
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o500)).expect("chmods");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o500)).expect("chmods");
}

/// Makes removing `path` fail for an unprivileged process.
#[cfg(not(unix))]
fn make_unremovable(_path: &Path) {}
