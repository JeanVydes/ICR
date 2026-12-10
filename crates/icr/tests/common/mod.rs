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
    evidence::{
        AssertionOutcome, AssertionRecord, EvidenceIndex, ObservationRecord, PublisherIdentity,
        Source, SourceLocation, SourceRevision, VerificationScope,
    },
    records::{ApiSurface, Provider},
};

pub fn dataset_dir(name: &str) -> PathBuf {
    // Tests run in parallel threads of one process, so a name and a process id
    // are not unique: a counter keeps every call isolated.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "icr-dataset-{name}-{}-{serial}",
        std::process::id()
    ));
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
            model_id: "model-x-2026-01-01".parse().expect("valid"),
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
    write_manifest(dir);
    write_provider(dir);
    write_model(dir);
    write_surface(dir);
    write_offering(dir);
    write_contract(dir);
    write(dir, "evidence.json", &evidence_document());
}

fn write_manifest(dir: &std::path::Path) {
    write(
        dir,
        "manifest.json",
        &serde_json::json!({ "schema_version": "0.1.0", "format": "icr" }),
    );
}

fn write_provider(dir: &std::path::Path) {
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
}

fn write_model(dir: &std::path::Path) {
    write(
        dir,
        "models/example-lab/model-x.json",
        &serde_json::json!({
            "key": "example-lab/model-x",
            "name": "Model X",
            "lifecycle": { "state": "unknown" }
        }),
    );
}

fn write_surface(dir: &std::path::Path) {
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
}

fn write_offering(dir: &std::path::Path) {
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
            "lifecycle": {
                "state": "disputed",
                "alternatives": [
                    { "value": "active", "evidence": [evidence()] },
                    { "value": "preview", "evidence": [observation_evidence()] }
                ]
            }
        }),
    );
}

fn write_contract(dir: &std::path::Path) {
    write(
        dir,
        "contracts/example-cloud/model-x-chat.json",
        &serde_json::json!({
            "id": "example-cloud/model-x-chat",
            "surface": "example-cloud/chat",
            "wire": {
                "family": "example-chat",
                "operations": [{
                    "operation": "generation",
                    "transport": { "state": "established", "value": "http", "evidence": [evidence()] },
                    "execution": [
                        { "state": "established", "value": { "mode": "unary" }, "evidence": [evidence()] },
                        { "state": "established", "value": { "mode": "stream" }, "evidence": [observation_evidence()] }
                    ]
                }]
            },
            "operations": ["generation"],
            "generation": {
                "input": { "text": { "state": "established", "value": true, "evidence": [evidence()] } },
                "output": { "text": { "state": "established", "value": true, "evidence": [evidence()] } },
                "tools": {
                    "calling": { "state": "unknown" },
                    "parallel_calls": { "state": "unknown" },
                    "arguments": { "state": "unknown" }
                },
                "reasoning": {
                    "format": { "state": "unknown" },
                    "replay": { "state": "unknown" },
                    "control": { "state": "unknown" }
                },
                "streaming": {
                    "framing": { "state": "established", "value": "sse", "evidence": [observation_evidence()] },
                    "termination": { "state": "established", "value": "sentinel_required", "evidence": [observation_evidence()] },
                    "usage": { "state": "unknown" }
                },
                "limits": {
                    "context_window": { "state": "unknown" },
                    "max_output_tokens": { "state": "unknown" }
                }
            },
            "quirks": {
                "assertions": [{
                    "surface": "example-cloud/chat",
                    "operation": "generation",
                    "scope": { "validity": {} },
                    "deviation": {
                        "value": { "stream_framing": "sse" },
                        "evidence": [observation_evidence()]
                    }
                }]
            }
        }),
    );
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

/// The revision the fixture proposals declare as their base.
pub fn fixture_revision() -> icr::identity::RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// Integrates a proposal against the current fixture revision, with no prior
/// admissions.
#[allow(dead_code, reason = "shared helper used by some test binaries only")]
pub fn integrate_now(
    base: &icr::Registry,
    proposal: &icr::integration::Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = icr::integration::Semantics::new();
    semantics.record_revision(fixture_revision());
    icr::integration::integrate(base, proposal, &fixture_revision(), &semantics)
}

/// Integrates a proposal that was already admitted under its identity.
#[allow(dead_code, reason = "shared helper used by some test binaries only")]
pub fn integrate_replay(
    base: &icr::Registry,
    proposal: &icr::integration::Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = icr::integration::Semantics::new();
    semantics.record_revision(fixture_revision());
    semantics.admit(proposal)?;
    icr::integration::integrate(base, proposal, &fixture_revision(), &semantics)
}
