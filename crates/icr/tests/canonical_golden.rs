//! Golden canonical bytes and digests, checked independently by
//! `fixtures/canonical/verify.py`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::canonical::{canonical_digest, canonical_json};

/// One golden case: a JSON document, its canonical bytes and its digest.
fn cases() -> Vec<(&'static str, serde_json::Value)> {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/canonical");
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(fixtures)
        .expect("the fixture directory exists")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
                && path.file_name().is_some_and(|name| name != "expected.json")
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let document: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&path).expect("reads"))
                    .expect("parses");
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a file name");
            let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
            (name, document)
        })
        .collect()
}

#[test]
fn golden_canonical_bytes_and_digests() {
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/canonical/expected.json"),
        )
        .expect("reads expected.json"),
    )
    .expect("parses expected.json");

    let cases = cases();
    assert!(!cases.is_empty(), "there is at least one golden fixture");
    for (name, document) in cases {
        let bytes = canonical_json(&document).expect("canonical");
        let digest = canonical_digest(&document).expect("digest");
        let Some(expected_case) = expected.get(name) else {
            panic!("no expected entry for {name}; names are {expected}");
        };
        assert_eq!(
            bytes,
            expected_case["canonical"].as_str().expect("bytes"),
            "{name}"
        );
        assert_eq!(
            digest.to_hex(),
            expected_case["sha256"].as_str().expect("digest"),
            "{name}"
        );
    }
}

#[test]
fn the_independent_python_verifier_agrees() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/canonical");
    let output = std::process::Command::new("python3")
        .arg(fixtures.join("verify.py"))
        .output()
        .expect("python3 runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
