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

use icr::{
    evidence::{EvidenceIndex, SourceRevision},
    records::{ApiSurface, Provider},
};

pub fn dataset_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("icr-dataset-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("creates the dataset directory");
    dir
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

pub fn source_revisions() -> serde_json::Value {
    let revision = SourceRevision {
        id: "example-cloud/docs-r1".parse().expect("valid"),
        source: "example-cloud/docs".parse().expect("valid"),
        retrieved_at: "2026-01-02T03:04:05Z".parse().expect("valid timestamp"),
        digest: "a".repeat(64).parse().expect("valid digest"),
        effective_url: "https://docs.example.invalid/models"
            .parse()
            .expect("valid url"),
        upstream_revision: None,
    };
    let mut revisions = BTreeMap::new();
    revisions.insert(revision.id.clone(), revision);
    serde_json::to_value(EvidenceIndex {
        revisions,
        observations: BTreeMap::new(),
    })
    .expect("serializes")
}

pub fn valid_dataset(dir: &std::path::Path) {
    write(
        dir,
        "manifest.json",
        &serde_json::json!({
            "schema_version": "0.1.0",
            "format": "icr"
        }),
    );
    write(
        dir,
        "providers/example-cloud.json",
        &serde_json::json!({
            "id": "example-cloud",
            "name": "Example Cloud",
            "website": "https://example.invalid",
            "documentation": { "sources": ["example-cloud/docs"] },
            "lifecycle": { "state": "established", "value": "active", "evidence": [evidence()] }
        }),
    );
    write(
        dir,
        "models/example-lab/model-x.json",
        &serde_json::json!({
            "key": "example-lab/model-x",
            "name": "Model X",
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(
        dir,
        "surfaces/example-cloud/chat.json",
        &serde_json::json!({
            "id": "example-cloud/chat",
            "provider": "example-cloud",
            "wire": "example-chat",
            "base_url": { "state": "established", "value": "https://api.example.invalid/v1", "evidence": [evidence()] },
            "routes": {
                "inference": { "state": "established", "value": "/chat/completions", "evidence": [evidence()] }
            }
        }),
    );
    write(
        dir,
        "offerings/example-cloud/model-x.json",
        &serde_json::json!({
            "id": "example-cloud/model-x",
            "provider": "example-cloud",
            "model": { "state": "established", "value": "example-lab/model-x", "evidence": [evidence()] },
            "bindings": [{
                "surface": "example-cloud/chat",
                "model_id": "model-x-2026-01-01",
                "contract": "example-cloud/model-x-chat"
            }],
            "lifecycle": { "state": "unknown" }
        }),
    );
    write(dir, "evidence.json", &source_revisions());
}

#[allow(dead_code, reason = "shared fixture used by some test binaries only")]
pub fn provider_record() -> Provider {
    serde_json::from_value(serde_json::json!({
        "id": "example-cloud",
        "name": "Example Cloud",
        "documentation": { "sources": [] },
        "lifecycle": { "state": "unknown" }
    }))
    .expect("parses")
}

#[allow(dead_code, reason = "shared fixture used by some test binaries only")]
pub fn surface_record(id: &str, provider: &str) -> ApiSurface {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "provider": provider,
        "wire": "example-chat",
        "base_url": { "state": "unknown" },
        "routes": {}
    }))
    .expect("parses")
}
