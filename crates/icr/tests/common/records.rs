//! Provider, model, surface, offering and contract fixtures.
//!
//! The entities are fictitious and exist only to exercise the loader.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

use icr::records::{ApiSurface, Provider};

use super::{evidence, observation_evidence, write};

pub(super) fn write_manifest(dir: &std::path::Path) {
    write(
        dir,
        "manifest.json",
        &serde_json::json!({ "schema_version": "0.1.0", "format": "icr" }),
    );
}

pub(super) fn write_provider(dir: &std::path::Path) {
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

pub(super) fn write_model(dir: &std::path::Path) {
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

pub(super) fn write_surface(dir: &std::path::Path) {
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

pub(super) fn write_offering(dir: &std::path::Path) {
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

pub(super) fn write_contract(dir: &std::path::Path) {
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
