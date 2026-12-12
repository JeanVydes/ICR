//! Resource lifecycle probes for Responses conversations and uploaded files.

use super::super::{LiveProbeReport, SubqProbeError};
use super::{BODY_LIMIT, send};
use futures_util::StreamExt;
use sha2::{Digest as _, Sha256};

pub(super) async fn run_continuation(
    client: &reqwest::Client,
    token: &str,
) -> Result<Vec<LiveProbeReport>, SubqProbeError> {
    let first = serde_json::json!({"model":"subq-savant-1.4","input":"Remember the synthetic code: cobalt-17. Reply only acknowledged.","max_output_tokens":16});
    let mut first_report = send(
        client,
        token,
        "subq/raw/responses/continuation-seed",
        "/v1/responses",
        first,
        &["seed_response_id", "seed_conversation_id"],
    )
    .await?;
    let response_id = first_report
        .response
        .get("id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let conversation_id = first_report
        .response
        .pointer("/conversation/id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let Some(response_id) = response_id else {
        first_report.classification.clear();
        first_report
            .classification
            .push_str("continuation_seed_missing_id_indeterminate");
        first_report.resource_cleanup =
            delete_conversation(client, token, conversation_id.as_deref()).await;
        return Ok(vec![first_report]);
    };
    let second = serde_json::json!({"model":"subq-savant-1.4","input":"What synthetic code should you recall? Reply with the code only.","previous_response_id":response_id,"max_output_tokens":16});
    let second_result = send(
        client,
        token,
        "subq/raw/responses/continuation-followup",
        "/v1/responses",
        second,
        &[
            "continuation_response_id",
            "continued_from_seed",
            "recalled_synthetic_code",
        ],
    )
    .await;
    let Ok(mut second_report) = second_result else {
        let cleanup = delete_conversation(client, token, conversation_id.as_deref()).await;
        first_report.resource_cleanup = cleanup;
        first_report.classification.clear();
        first_report
            .classification
            .push_str("continuation_followup_failed_after_seed");
        return Ok(vec![first_report]);
    };
    if second_report
        .response
        .get("id")
        .and_then(serde_json::Value::as_str)
        .is_some()
    {
        second_report
            .checks
            .push("continuation_response_id".to_owned());
    }
    if second_report
        .response
        .get("previous_response_id")
        .and_then(serde_json::Value::as_str)
        == Some(response_id.as_str())
    {
        second_report.checks.push("continued_from_seed".to_owned());
    }
    if response_text(&second_report.response).is_some_and(|text| text.contains("cobalt-17")) {
        second_report
            .checks
            .push("recalled_synthetic_code".to_owned());
    }
    second_report.classification.clear();
    second_report.classification.push_str(
        if second_report.checks.len() == second_report.expected_assertions.len() {
            "observed_expected_contract"
        } else {
            "observed_unexpected_contract"
        },
    );
    second_report.resource_cleanup =
        delete_conversation(client, token, conversation_id.as_deref()).await;
    first_report.resource_cleanup = second_report.resource_cleanup.clone();
    Ok(vec![first_report, second_report])
}

fn response_text(value: &serde_json::Value) -> Option<String> {
    value
        .get("output")?
        .as_array()?
        .iter()
        .filter_map(|item| item.get("content")?.as_array())
        .flatten()
        .filter_map(|part| part.get("text")?.as_str())
        .map(str::to_owned)
        .next()
}

pub(super) async fn run_file_lifecycle(
    client: &reqwest::Client,
    token: &str,
) -> Result<LiveProbeReport, SubqProbeError> {
    let content = b"ICR synthetic file lifecycle probe; no user data.\n";
    let file_digest = format!("{:x}", Sha256::digest(content));
    let response = client
        .post("https://api.subq.ai/v1/files")
        .bearer_auth(token)
        .multipart(
            reqwest::multipart::Form::new()
                .text("purpose", "assistants")
                .part(
                    "file",
                    reqwest::multipart::Part::bytes(content.to_vec())
                        .file_name("icr-probe.txt")
                        .mime_str("text/plain")
                        .map_err(|_| SubqProbeError::Transport)?,
                ),
        )
        .send()
        .await
        .map_err(|_| SubqProbeError::Transport)?;
    let status = response.status().as_u16();
    let bytes = collect(response).await?;
    let parsed: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| SubqProbeError::InvalidJson)?;
    let id = parsed
        .get("id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let mut checks = Vec::new();
    if parsed.get("purpose").and_then(serde_json::Value::as_str) == Some("assistants") {
        checks.push("file_purpose_assistants".to_owned());
    }
    if parsed
        .get("status")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| s == "processed" || s == "uploaded")
    {
        checks.push("file_lifecycle_status".to_owned());
    }
    let cleanup = if let Some(id) = id.as_deref() {
        delete_file(client, token, id).await
    } else {
        None
    };
    if cleanup.as_deref() == Some("file_deleted") {
        checks.push("file_deleted".to_owned());
    }
    let request = serde_json::json!({"purpose":"assistants","filename":"icr-probe.txt","content_sha256":file_digest,"content_bytes":content.len()});
    let request_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&request).map_err(|_| SubqProbeError::InvalidJson)?)
    );
    let response_sha256 = format!("{:x}", Sha256::digest(&bytes));
    let expected = vec![
        "file_purpose_assistants".to_owned(),
        "file_lifecycle_status".to_owned(),
        "file_deleted".to_owned(),
    ];
    Ok(LiveProbeReport {
        probe_id: "subq/raw/files/lifecycle".to_owned(),
        expected_assertions: expected,
        endpoint: "/v1/files".to_owned(),
        model_id: None,
        wire: "subq.files".to_owned(),
        status,
        classification: if checks.len() == 3 {
            "observed_expected_contract"
        } else {
            "observed_unexpected_contract"
        }
        .to_owned(),
        request_sha256,
        response_sha256,
        request_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &serde_json::to_vec(&request).map_err(|_| SubqProbeError::InvalidJson)?,
        ),
        request,
        response: parsed,
        response_evidence_base64: base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &bytes,
        ),
        scope: "subq.ai/files/lifecycle".to_owned(),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id: None,
        resource_cleanup: cleanup,
    })
}

async fn delete_conversation(
    client: &reqwest::Client,
    token: &str,
    id: Option<&str>,
) -> Option<String> {
    let id = id?;
    if !safe_resource_id(id) {
        return Some("cleanup_refused_invalid_resource_id".to_owned());
    }
    match client
        .delete(format!("https://api.subq.ai/v1/conversations/{id}"))
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() || r.status().as_u16() == 404 => {
            Some("conversation_deleted_or_absent".to_owned())
        }
        Ok(r) => Some(format!("cleanup_http_{}", r.status().as_u16())),
        Err(_) => Some("cleanup_network_failure".to_owned()),
    }
}

async fn delete_file(client: &reqwest::Client, token: &str, id: &str) -> Option<String> {
    if !safe_resource_id(id) {
        return Some("cleanup_refused_invalid_resource_id".to_owned());
    }
    match client
        .delete(format!("https://api.subq.ai/v1/files/{id}"))
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() || r.status().as_u16() == 404 => {
            Some("file_deleted".to_owned())
        }
        Ok(r) => Some(format!("cleanup_http_{}", r.status().as_u16())),
        Err(_) => Some("cleanup_network_failure".to_owned()),
    }
}

fn safe_resource_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(super) async fn collect(response: reqwest::Response) -> Result<Vec<u8>, SubqProbeError> {
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| SubqProbeError::Transport)?;
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|n| n > BODY_LIMIT)
        {
            return Err(SubqProbeError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
