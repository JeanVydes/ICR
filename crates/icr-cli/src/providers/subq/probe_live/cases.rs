//! Additional bounded `SubQ` protocol cases outside the basic generation path.

use sha2::{Digest as _, Sha256};
use std::time::Duration;
use url::Url;

mod behavior;
mod check;
mod resources;
use behavior::{run_cache_observation, run_stream_termination};
use check::check;
use resources::{run_continuation, run_file_lifecycle};

use super::{LiveProbeReport, SubqProbeError};

const BODY_LIMIT: usize = 1_048_576;

/// Runs a sequential, budgeted set of synthetic protocol cases.
///
/// # Errors
///
/// Returns an error when transport or response parsing fails or a response
/// exceeds the fixed bound. Provider rejections remain report outcomes.
pub async fn probe_subq_extended(token: &str) -> Result<Vec<LiveProbeReport>, SubqProbeError> {
    if token.trim().is_empty() {
        return Err(SubqProbeError::MissingCredential);
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|_| SubqProbeError::Transport)?;
    let definitions = cases();
    let mut reports = Vec::with_capacity(definitions.len().saturating_add(2));
    for (name, path, body, expected) in definitions {
        reports.push(send(&client, token, name, path, body, expected).await?);
    }
    reports.extend(run_continuation(&client, token).await?);
    reports.push(run_file_lifecycle(&client, token).await?);
    reports.push(run_stream_termination(&client, token).await?);
    reports.extend(run_cache_observation(&client, token).await?);
    Ok(reports)
}

type Case = (
    &'static str,
    &'static str,
    serde_json::Value,
    &'static [&'static str],
);

fn cases() -> Vec<Case> {
    vec![
        (
            "subq/raw/chat/reasoning-low",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Answer with one word: blue."}],"reasoning_effort":"low","max_tokens":32,"stream":false}),
            &["model_identity", "assistant_message", "reasoning_usage"],
        ),
        (
            "subq/raw/chat/tool-call",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Call the function icr_probe_echo with status set to ready. Do not answer in prose."}],"tools":[{"type":"function","function":{"name":"icr_probe_echo","description":"Return a status object","parameters":{"type":"object","properties":{"status":{"type":"string","enum":["ready"]}},"required":["status"],"additionalProperties":false}}}],"tool_choice":{"type":"function","function":{"name":"icr_probe_echo"}},"max_tokens":32,"stream":false}),
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
        ),
        (
            "subq/raw/chat/structured-output",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Return ok=true and count=3."}],"response_format":{"type":"json_schema","json_schema":{"name":"icr_probe","strict":true,"schema":{"type":"object","properties":{"ok":{"type":"boolean"},"count":{"type":"integer"}},"required":["ok","count"],"additionalProperties":false}}},"max_tokens":32,"stream":false}),
            &["structured_object", "structured_values"],
        ),
        (
            "subq/raw/chat/unsupported-temperature",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Reply ok."}],"temperature":0,"max_tokens":16,"stream":false}),
            &["parameter_supported:temperature"],
        ),
        (
            "subq/raw/chat/reasoning-none",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Reply ok."}],"reasoning_effort":"none","max_tokens":16,"stream":false}),
            &["parameter_supported:reasoning"],
        ),
        (
            "subq/raw/chat/output-budget",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Answer with one word: green."}],"max_tokens":16,"stream":false}),
            &["completion_within_budget", "usage_reported"],
        ),
        (
            "subq/raw/chat/max-completion-tokens",
            "/v1/chat/completions",
            serde_json::json!({"model":"subq-savant-1.4","messages":[{"role":"user","content":"Reply with one word: amber."}],"max_completion_tokens":16,"stream":false}),
            &["completion_within_budget", "usage_reported"],
        ),
        (
            "subq/raw/systemone/choice",
            "/v1/systemone",
            serde_json::json!({"model":"subq-snap-1.3","state":"A synthetic routing example: choose the blue queue.","questions":{"route":{"type":"choice","instructions":"Which queue is named?","criteria":{"blue":"The blue queue","green":"The green queue"}}}}),
            &["decision_model", "named_choice", "choice_probability"],
        ),
    ]
}

async fn send(
    client: &reqwest::Client,
    token: &str,
    name: &str,
    path: &str,
    body: serde_json::Value,
    expected: &[&str],
) -> Result<LiveProbeReport, SubqProbeError> {
    let serialized = serde_json::to_vec(&body).map_err(|_| SubqProbeError::InvalidJson)?;
    let request_sha256 = format!("{:x}", Sha256::digest(&serialized));
    let response = client
        .post(Url::parse(&format!("https://api.subq.ai{path}")).map_err(|_| SubqProbeError::Url)?)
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
    let response_bytes = resources::collect(response).await?;
    let response_sha256 = format!("{:x}", Sha256::digest(&response_bytes));
    let parsed: serde_json::Value =
        serde_json::from_slice(&response_bytes).map_err(|_| SubqProbeError::InvalidJson)?;
    let checks = check(name, status, &parsed);
    let precise_rejection = checks
        .iter()
        .any(|check| check.starts_with("precise_rejection:"));
    let classification = if precise_rejection {
        "observed_unsupported_parameter"
    } else if checks.len() == expected.len() {
        "observed_expected_contract"
    } else if (200..300).contains(&status) {
        "observed_unexpected_contract"
    } else if status == 401 {
        "authentication_failure"
    } else if status == 403 {
        "permission_failure"
    } else if status == 429 {
        "rate_limited_indeterminate"
    } else if status >= 500 {
        "provider_failure_indeterminate"
    } else {
        "controlled_request_rejection_or_error"
    }
    .to_owned();
    Ok(LiveProbeReport {
        probe_id: name.to_owned(),
        expected_assertions: expected.iter().map(|v| (*v).to_owned()).collect(),
        endpoint: path.to_owned(),
        model_id: Some(
            if path == "/v1/systemone" {
                "subq-snap-1.3"
            } else {
                "subq-savant-1.4"
            }
            .to_owned(),
        ),
        wire: if path == "/v1/systemone" {
            "subq.systemone"
        } else if path == "/v1/responses" {
            "openai.responses"
        } else {
            "openai.chat"
        }
        .to_owned(),
        status,
        classification,
        response_sha256,
        request_sha256,
        request: body,
        response: parsed,
        request_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &serialized,
        ),
        response_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &response_bytes,
        ),
        scope: format!(
            "subq.ai/{}/{}",
            if path == "/v1/systemone" {
                "subq-snap-1.3"
            } else {
                "subq-savant-1.4"
            },
            path.trim_start_matches('/')
        ),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id,
        resource_cleanup: None,
    })
}
