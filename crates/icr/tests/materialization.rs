//! Public Registry materialization API regression.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "synthetic dataset fixtures are expected to be valid"
)]

mod common;

use common::{dataset_dir, valid_dataset};
use icr::Registry;

#[test]
fn materialized_files_round_trip_through_the_registry_loader() {
    let source = dataset_dir("materialization-source");
    valid_dataset(&source);
    let registry = Registry::load(&source).expect("loads synthetic Registry");
    let files = registry
        .materialized_files()
        .expect("serializes validated Registry");
    assert!(files.contains_key("manifest.json"));
    assert!(files.contains_key("evidence.json"));

    let destination = source.join("materialized");
    for (relative, bytes) in files {
        let path = destination.join(relative);
        std::fs::create_dir_all(path.parent().expect("file parent"))
            .expect("creates materialized parent");
        std::fs::write(path, bytes).expect("writes materialized file");
    }
    let reloaded = Registry::load(&destination).expect("reloads materialized Registry");
    assert_eq!(reloaded, registry);
}
