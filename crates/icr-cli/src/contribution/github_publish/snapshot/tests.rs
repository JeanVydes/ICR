#![allow(
    clippy::expect_used,
    reason = "focused snapshot tests use small deterministic fixtures"
)]

use super::evidence::{bind_report_metadata, read_evidence_bundle};
use base64::Engine as _;
use icr::{evidence::EvidenceIndex, probe::LiveProbeReport};
use sha2::{Digest as _, Sha256};

fn report() -> LiveProbeReport {
    let request = serde_json::json!({"model":"subq-savant-1.4"});
    let response = serde_json::json!({"id":"synthetic-response"});
    let request_bytes = serde_json::to_vec(&request).expect("request bytes");
    let response_bytes = serde_json::to_vec(&response).expect("response bytes");
    LiveProbeReport {
        probe_id: "subq/raw/chat/basic".to_owned(),
        expected_assertions: vec!["chat_message_shape".to_owned()],
        endpoint: "/v1/chat/completions".to_owned(),
        model_id: Some("subq-savant-1.4".to_owned()),
        wire: "openai.chat".to_owned(),
        status: 200,
        classification: "observed_expected_shape".to_owned(),
        response_sha256: format!("{:x}", Sha256::digest(&response_bytes)),
        request_sha256: format!("{:x}", Sha256::digest(&request_bytes)),
        request,
        response,
        request_evidence_base64: base64::engine::general_purpose::STANDARD.encode(request_bytes),
        response_evidence_base64: base64::engine::general_purpose::STANDARD.encode(response_bytes),
        scope: "subq.ai/subq-savant-1.4/openai.chat".to_owned(),
        observed_at: "2026-12-12T12:00:00Z".to_owned(),
        checks: vec!["chat_message_shape".to_owned()],
        request_id: None,
        resource_cleanup: None,
    }
}

fn index(report: &LiveProbeReport) -> EvidenceIndex {
    crate::providers::subq::probe_live::evidence_index(std::slice::from_ref(report))
        .expect("evidence index")
}

#[test]
fn indexed_report_metadata_is_bound_to_the_candidate_observation() {
    let original = report();
    let index = index(&original);
    assert!(
        bind_report_metadata(&original, &index)
            .expect("original report binds")
            .is_some()
    );

    let mut changed_check = original.clone();
    changed_check.checks.clear();
    assert!(bind_report_metadata(&changed_check, &index).is_err());

    let mut changed_status = original.clone();
    changed_status.status = 401;
    assert!(bind_report_metadata(&changed_status, &index).is_err());

    let mut changed_endpoint = original;
    changed_endpoint.endpoint = "/v1/responses".to_owned();
    assert!(bind_report_metadata(&changed_endpoint, &index).is_err());

    let mut changed_cleanup = report();
    changed_cleanup.resource_cleanup = Some("cleanup_failed".to_owned());
    assert!(bind_report_metadata(&changed_cleanup, &index).is_err());
}

#[test]
fn bundle_size_is_checked_before_reading_the_file() {
    let path = std::env::temp_dir().join(format!(
        "icr-oversized-evidence-bundle-{}",
        std::process::id()
    ));
    let file = std::fs::File::create(&path).expect("create sparse file");
    file.set_len(super::EVIDENCE_BUNDLE_LIMIT as u64 + 1)
        .expect("extend sparse file");
    assert!(read_evidence_bundle(&path).is_err());
    std::fs::remove_file(path).expect("remove sparse file");
}
