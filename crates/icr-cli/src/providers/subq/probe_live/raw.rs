//! Independent raw HTTP probes; no Norte wire encoding or decoding.

use super::{LiveProbeReport, SubqProbeError};
use futures_util::StreamExt;
use sha2::{Digest as _, Sha256};
use std::time::Duration;
use url::Url;

const MAX_RESPONSE_BYTES: usize = 1_048_576;

/// Directly probes Chat Completions with a synthetic, bounded request.
///
/// # Errors
///
/// Returns a typed error when transport fails, the response exceeds the hard
/// bound, or the provider returns malformed JSON.
pub async fn probe_subq_chat(token: &str) -> Result<LiveProbeReport, SubqProbeError> {
    probe(
        token,
        "/v1/chat/completions",
        serde_json::json!({
            "model": "subq-savant-1.4",
            "messages": [{"role":"user","content":"Reply with exactly ICR probe ok."}],
            "max_tokens": 32,
            "stream": false
        }),
    )
    .await
}

/// Directly probes Responses with a synthetic, bounded request.
///
/// # Errors
///
/// Returns a typed error when transport fails, the response exceeds the hard
/// bound, or the provider returns malformed JSON.
pub async fn probe_subq_responses(token: &str) -> Result<LiveProbeReport, SubqProbeError> {
    probe(
        token,
        "/v1/responses",
        serde_json::json!({
            "model": "subq-savant-1.4",
            "input": "Reply with exactly ICR probe ok.",
            "max_output_tokens": 32,
            "store": false
        }),
    )
    .await
}

async fn probe(
    token: &str,
    path: &str,
    body: serde_json::Value,
) -> Result<LiveProbeReport, SubqProbeError> {
    if token.trim().is_empty() {
        return Err(SubqProbeError::MissingCredential);
    }
    let url = Url::parse(&format!("https://api.subq.ai{path}")).map_err(|_| SubqProbeError::Url)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|_| SubqProbeError::Transport)?;
    let request_bytes = serde_json::to_vec(&body).map_err(|_| SubqProbeError::InvalidJson)?;
    let request_sha256 = format!("{:x}", Sha256::digest(&request_bytes));
    let response = client
        .post(url)
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|_| SubqProbeError::Transport)?;
    let status = response.status().as_u16();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let response_bytes = read_limited(response).await?;
    let digest = format!("{:x}", Sha256::digest(&response_bytes));
    let parsed: serde_json::Value =
        serde_json::from_slice(&response_bytes).map_err(|_| SubqProbeError::InvalidJson)?;
    let checks = check_structure(path, status, &parsed);
    let classification = classify(status, &checks);
    let resource_cleanup = if path == "/v1/responses" {
        cleanup_conversation(
            &client,
            token,
            parsed
                .pointer("/conversation/id")
                .and_then(serde_json::Value::as_str),
        )
        .await
    } else {
        None
    };
    Ok(LiveProbeReport {
        probe_id: if path == "/v1/responses" {
            "subq/raw/responses/basic"
        } else {
            "subq/raw/chat/basic"
        }
        .to_owned(),
        expected_assertions: if path == "/v1/responses" {
            [
                "response_has_id",
                "model_identity",
                "responses_output_array",
                "responses_completed",
                "usage_accounting",
            ]
            .map(str::to_owned)
            .to_vec()
        } else {
            [
                "response_has_id",
                "model_identity",
                "chat_message_shape",
                "finish_reason",
                "usage_accounting",
            ]
            .map(str::to_owned)
            .to_vec()
        },
        endpoint: path.to_owned(),
        model_id: Some("subq-savant-1.4".to_owned()),
        wire: if path == "/v1/responses" {
            "openai.responses"
        } else {
            "openai.chat"
        }
        .to_owned(),
        status,
        classification,
        response_sha256: digest,
        request_sha256,
        request: body,
        response: parsed,
        request_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &request_bytes,
        ),
        response_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &response_bytes,
        ),
        scope: format!("subq.ai/subq-savant-1.4/{}", path.trim_start_matches('/')),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id,
        resource_cleanup,
    })
}

async fn cleanup_conversation(
    client: &reqwest::Client,
    token: &str,
    id: Option<&str>,
) -> Option<String> {
    let id = id?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return Some("cleanup_refused_invalid_resource_id".to_owned());
    }
    let url = format!("https://api.subq.ai/v1/conversations/{id}");
    match client.delete(url).bearer_auth(token).send().await {
        Ok(response) if response.status().is_success() || response.status().as_u16() == 404 => {
            Some("conversation_deleted_or_absent".to_owned())
        }
        Ok(response) => Some(format!("cleanup_http_{}", response.status().as_u16())),
        Err(_) => Some("cleanup_network_failure".to_owned()),
    }
}

async fn read_limited(response: reqwest::Response) -> Result<Vec<u8>, SubqProbeError> {
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| SubqProbeError::Transport)?;
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|size| size > MAX_RESPONSE_BYTES)
        {
            return Err(SubqProbeError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn check_structure(path: &str, status: u16, value: &serde_json::Value) -> Vec<String> {
    if !(200..300).contains(&status) {
        return Vec::new();
    }
    let mut checks = Vec::new();
    if value
        .get("id")
        .and_then(serde_json::Value::as_str)
        .is_some()
    {
        checks.push("response_has_id".to_owned());
    }
    if path == "/v1/chat/completions" {
        if value.get("model").and_then(serde_json::Value::as_str) == Some("subq-savant-1.4") {
            checks.push("model_identity".to_owned());
        }
        if value
            .pointer("/choices/0/message/role")
            .and_then(serde_json::Value::as_str)
            == Some("assistant")
            && value
                .pointer("/choices/0/message/content")
                .and_then(serde_json::Value::as_str)
                .is_some()
        {
            checks.push("chat_message_shape".to_owned());
        }
        if value
            .pointer("/choices/0/finish_reason")
            .and_then(serde_json::Value::as_str)
            .is_some()
        {
            checks.push("finish_reason".to_owned());
        }
        if [
            "/usage/prompt_tokens",
            "/usage/completion_tokens",
            "/usage/total_tokens",
        ]
        .iter()
        .all(|pointer| {
            value
                .pointer(pointer)
                .and_then(serde_json::Value::as_u64)
                .is_some()
        }) {
            checks.push("usage_accounting".to_owned());
        }
    } else {
        if value.get("model").and_then(serde_json::Value::as_str) == Some("subq-savant-1.4") {
            checks.push("model_identity".to_owned());
        }
        if value
            .get("output")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|items| {
                items.iter().any(|item| {
                    item.get("type").and_then(serde_json::Value::as_str) == Some("message")
                        && item
                            .pointer("/content/0/text")
                            .and_then(serde_json::Value::as_str)
                            .is_some()
                })
            })
        {
            checks.push("responses_output_array".to_owned());
        }
        if value.get("status").and_then(serde_json::Value::as_str) == Some("completed") {
            checks.push("responses_completed".to_owned());
        }
        if ["/usage/input_tokens", "/usage/output_tokens"]
            .iter()
            .all(|pointer| {
                value
                    .pointer(pointer)
                    .and_then(serde_json::Value::as_u64)
                    .is_some()
            })
        {
            checks.push("usage_accounting".to_owned());
        }
    }
    checks
}

fn classify(status: u16, checks: &[String]) -> String {
    match status {
        200..=299 if checks.len() == 5 => "observed_expected_shape",
        200..=299 => "observed_unexpected_shape",
        401 => "authentication_failure",
        403 => "permission_failure",
        404 | 405 | 501 => "route_or_operation_not_found_requires_confirmation",
        429 => "rate_limited_indeterminate",
        400..=499 => "request_or_policy_rejection_indeterminate",
        500..=599 => "provider_failure_indeterminate",
        _ => "unexpected_status_indeterminate",
    }
    .to_owned()
}

#[cfg(test)]
mod tests;
