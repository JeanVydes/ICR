//! Raw streaming and cache observation cases.

use super::resources;
use super::{LiveProbeReport, SubqProbeError, send};
use sha2::{Digest as _, Sha256};

pub(super) async fn run_stream_termination(
    client: &reqwest::Client,
    token: &str,
) -> Result<LiveProbeReport, SubqProbeError> {
    let body = serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Reply with exactly stream-ok."}],"max_tokens":32,"stream":true,"stream_options":{"include_usage":true}});
    let request_bytes = serde_json::to_vec(&body).map_err(|_| SubqProbeError::InvalidJson)?;
    let request_sha256 = format!("{:x}", Sha256::digest(&request_bytes));
    let response = client
        .post("https://api.subq.ai/v1/chat/completions")
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|_| SubqProbeError::Transport)?;
    let status = response.status().as_u16();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = resources::collect(response).await?;
    let response_sha256 = format!("{:x}", Sha256::digest(&bytes));
    let raw = String::from_utf8_lossy(&bytes).into_owned();
    let data_lines: Vec<&str> = raw
        .lines()
        .filter_map(|line| line.trim().strip_prefix("data:"))
        .map(str::trim)
        .collect();
    let mut checks = Vec::new();
    if data_lines.last() == Some(&"[DONE]") {
        checks.push("done_terminator".to_owned());
    }
    let mut has_delta = false;
    let mut has_usage = false;
    for data in data_lines.iter().filter(|line| **line != "[DONE]") {
        if let Ok(frame) = serde_json::from_str::<serde_json::Value>(data) {
            has_delta |= frame
                .pointer("/choices/0/delta")
                .is_some_and(serde_json::Value::is_object);
            has_usage |= frame.get("usage").is_some_and(serde_json::Value::is_object);
        }
    }
    if has_delta {
        checks.push("choice_delta_frame".to_owned());
    }
    if has_usage {
        checks.push("stream_usage_frame".to_owned());
    }
    let expected = [
        "done_terminator",
        "choice_delta_frame",
        "stream_usage_frame",
    ];
    let classification = if status == 200 && checks.len() == expected.len() {
        "observed_expected_contract"
    } else if status == 200 {
        "observed_unexpected_contract"
    } else if status == 401 {
        "authentication_failure"
    } else if status == 429 {
        "rate_limited_indeterminate"
    } else {
        "stream_request_rejected_or_indeterminate"
    };
    Ok(LiveProbeReport {
        probe_id: "subq/raw/chat/stream-termination".to_owned(),
        expected_assertions: expected.map(str::to_owned).to_vec(),
        endpoint: "/v1/chat/completions".to_owned(),
        model_id: Some("subq-savant-1.4".to_owned()),
        wire: "openai.chat".to_owned(),
        status,
        classification: classification.to_owned(),
        response_sha256,
        request_sha256,
        request: body,
        response: serde_json::json!({"raw_sse":raw}),
        request_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &request_bytes,
        ),
        response_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &bytes,
        ),
        scope: "subq.ai/subq-savant-1.4/v1/chat/completions/stream".to_owned(),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id,
        resource_cleanup: None,
    })
}

pub(super) async fn run_cache_observation(
    client: &reqwest::Client,
    token: &str,
) -> Result<Vec<LiveProbeReport>, SubqProbeError> {
    let body = serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Synthetic cache probe. Repeat this fixed phrase exactly: amber river north star. State only acknowledged."}],"max_tokens":16,"stream":false});
    let first = send(
        client,
        token,
        "subq/raw/chat/cache-prime",
        "/v1/chat/completions",
        body.clone(),
        &["usage_reported"],
    )
    .await?;
    let second = send(
        client,
        token,
        "subq/raw/chat/cache-repeat",
        "/v1/chat/completions",
        body,
        &["cache_usage_accounting"],
    )
    .await?;
    Ok(vec![first, second])
}
