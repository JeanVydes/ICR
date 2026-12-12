use super::*;

fn report(probe_id: &str, endpoint: &str, wire: &str, request_sha256: &str) -> LiveProbeReport {
    LiveProbeReport {
        probe_id: probe_id.to_owned(),
        expected_assertions: vec!["shape".to_owned()],
        endpoint: endpoint.to_owned(),
        model_id: Some("subq-savant-1.4".to_owned()),
        wire: wire.to_owned(),
        status: 200,
        classification: "observed_expected_contract".to_owned(),
        response_sha256: "a".repeat(64),
        request_sha256: request_sha256.to_owned(),
        request: serde_json::json!({"input":"synthetic"}),
        response: serde_json::json!({"output":"ok"}),
        request_evidence_base64: String::new(),
        response_evidence_base64: String::new(),
        scope: format!("subq.ai/{probe_id}"),
        observed_at: "2026-12-11T00:00:00Z".to_owned(),
        checks: vec!["shape".to_owned()],
        request_id: None,
        resource_cleanup: None,
    }
}

#[test]
fn same_response_from_distinct_probe_scopes_keeps_both_observations() {
    let reports = [
        report(
            "subq/raw/chat/a",
            "/v1/chat/completions",
            "openai.chat",
            &"b".repeat(64),
        ),
        report(
            "subq/raw/responses/b",
            "/v1/responses",
            "openai.responses",
            &"c".repeat(64),
        ),
    ];
    let evidence = evidence_index(&reports).expect("evidence index");
    assert_eq!(evidence.observations.len(), 2);
    assert_eq!(evidence.revisions.len(), 2);
    assert_eq!(evidence.sources.len(), 2);
}

#[test]
fn repeated_identical_probe_has_stable_observation_identity() {
    let first = report(
        "subq/raw/chat/a",
        "/v1/chat/completions",
        "openai.chat",
        &"b".repeat(64),
    );
    let second = first.clone();
    let evidence = evidence_index(&[first, second]).expect("evidence index");
    assert_eq!(evidence.observations.len(), 1);
}
