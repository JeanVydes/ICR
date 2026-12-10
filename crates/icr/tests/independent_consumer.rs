//! The published snapshot is consumable without Rust.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    ledger::RegistrySchemaVersion,
    publication::{generate, publish},
};

#[test]
fn the_python_consumer_reads_a_published_snapshot() {
    let dir = dataset_dir("consumer");
    valid_dataset(&dir);
    let registry = Registry::load(&dir).expect("loads");
    let snapshot = generate(
        &registry,
        RegistrySchemaVersion::new(RegistrySchemaVersion::CURRENT).expect("valid"),
        None,
    )
    .expect("generates");
    let output = dir.join("dist");
    publish(&snapshot, &output).expect("publishes");

    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/consume_snapshot.py");
    let result = std::process::Command::new("python3")
        .arg(script)
        .arg(output.join("registry.json"))
        .output()
        .expect("python3 runs");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let printed = String::from_utf8_lossy(&result.stdout);
    assert!(
        printed.contains("example-cloud/model-x"),
        "the consumer lists the offering: {printed}"
    );
}
