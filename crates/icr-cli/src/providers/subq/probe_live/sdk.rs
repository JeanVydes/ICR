//! Norte SDK integration probe, intentionally separate from raw observations.

use super::{SdkProbeReport, SubqProbeError};
use url::Url;

/// Executes the same synthetic generation through Norte's `OpenAI` Chat adapter.
/// This is intentionally separate from the direct raw HTTP probe.
///
/// # Errors
///
/// Returns a typed error when the adapter cannot be configured or the SDK
/// cannot consume the response stream.
pub async fn probe_subq_norte_chat(token: &str) -> Result<SdkProbeReport, SubqProbeError> {
    use norte_core::{
        Capabilities, Message, Modality, ModelRef, ModelRequest, StreamingGranularity,
    };
    use norte_http::{Endpoint, WireAdapter};

    if token.trim().is_empty() {
        return Err(SubqProbeError::MissingCredential);
    }
    let mut profile = norte_openai::presets::openai_chat_preset()
        .and_then(|preset| preset.profile_with_key(token.to_owned()))
        .map_err(|_| SubqProbeError::Sdk)?;
    profile.provider = "subq".parse().map_err(|_| SubqProbeError::Sdk)?;
    profile.base_url = Url::parse("https://api.subq.ai/v1/").map_err(|_| SubqProbeError::Url)?;
    if !profile.endpoints.contains_key(&Endpoint::Inference) {
        return Err(SubqProbeError::Sdk);
    }
    let reference = ModelRef::new(
        profile.provider.clone(),
        "subq-savant-1.4".parse().map_err(|_| SubqProbeError::Sdk)?,
    );
    let capabilities = Capabilities::builder()
        .input(Modality::Text)
        .output(Modality::Text)
        .streaming(StreamingGranularity::Delta)
        .build();
    let adapter = norte_openai::OpenAiChat::new(reference.clone(), profile, capabilities)
        .map_err(|_| SubqProbeError::Sdk)?;
    let mut request = ModelRequest::new(
        reference,
        vec![Message::user("Reply with exactly ICR probe ok.")],
    );
    request.params.max_output_tokens = Some(32);
    consume_stream(
        &adapter,
        request,
        "subq.ai/subq-savant-1.4/openai.chat",
        "ICR probe ok.",
        false,
        token,
    )
    .await
}

/// Executes synthetic generation through Norte's `OpenAI` Responses adapter.
///
/// The returned report contains only structural and exact-output assertions;
/// generated text, response bodies, and credentials are not retained.
///
/// # Errors
///
/// Returns a typed error when the adapter cannot be configured or the SDK
/// cannot consume the response stream.
pub async fn probe_subq_norte_responses(token: &str) -> Result<SdkProbeReport, SubqProbeError> {
    use norte_core::{
        Capabilities, Message, Modality, ModelRef, ModelRequest, StreamingGranularity,
    };
    use norte_http::{Endpoint, WireAdapter};

    if token.trim().is_empty() {
        return Err(SubqProbeError::MissingCredential);
    }
    let mut profile = norte_openai::presets::openai_responses_preset()
        .and_then(|preset| preset.profile_with_key(token.to_owned()))
        .map_err(|_| SubqProbeError::Sdk)?;
    profile.provider = "subq".parse().map_err(|_| SubqProbeError::Sdk)?;
    profile.base_url = Url::parse("https://api.subq.ai/v1/").map_err(|_| SubqProbeError::Url)?;
    if !profile.endpoints.contains_key(&Endpoint::Responses) {
        return Err(SubqProbeError::Sdk);
    }
    let reference = ModelRef::new(
        profile.provider.clone(),
        "subq-savant-1.4".parse().map_err(|_| SubqProbeError::Sdk)?,
    );
    let capabilities = Capabilities::builder()
        .input(Modality::Text)
        .output(Modality::Text)
        .streaming(StreamingGranularity::Delta)
        .build();
    let adapter = norte_openai::OpenAiResponses::new(reference.clone(), profile, capabilities)
        .map_err(|_| SubqProbeError::Sdk)?;
    let mut request = ModelRequest::new(reference, vec![Message::user("Reply with exactly BLUE")]);
    request.params.max_output_tokens = Some(16);
    consume_stream(
        &adapter,
        request,
        "subq.ai/subq-savant-1.4/openai.responses",
        "BLUE",
        true,
        token,
    )
    .await
}

async fn consume_stream<M: norte_core::Model>(
    adapter: &M,
    mut request: norte_core::ModelRequest,
    scope: &str,
    expected_text: &str,
    cleanup_response_conversation: bool,
    cleanup_token: &str,
) -> Result<SdkProbeReport, SubqProbeError> {
    use futures_util::StreamExt;
    use norte_core::{Message, Role, StreamAccumulator, StreamLimits};

    let limits = StreamLimits {
        max_part_bytes: 16_384,
        max_total_bytes: 32_768,
        max_parts: 16,
        max_continuity_bytes: 16_384,
    };
    request.limits = limits;
    let mut stream = adapter.stream(request).await.map_err(classify_sdk_error)?;
    let mut accumulator = StreamAccumulator::new(limits);
    let mut conversation_id = None;
    let mut stream_failed = false;
    while let Some(event) = stream.next().await {
        let Ok(event) = event else {
            stream_failed = true;
            break;
        };
        if let norte_core::StreamEvent::ResponseMetadata {
            provider_conversation_id: Some(id),
            ..
        } = &event
        {
            conversation_id = Some(id.clone());
        }
        if accumulator.apply(event).is_err() {
            stream_failed = true;
            break;
        }
    }
    drop(stream);
    let resource_cleanup = if cleanup_response_conversation {
        Some(match conversation_id.as_deref() {
            Some(id) => delete_conversation(cleanup_token, id).await,
            None => "no_conversation_id_observed".to_owned(),
        })
    } else {
        None
    };
    if stream_failed {
        return Ok(incomplete_report(scope, resource_cleanup));
    }
    let Ok(result) = accumulator.finish() else {
        return Ok(incomplete_report(scope, resource_cleanup));
    };
    let output_parts = result.parts.len();
    let assistant = Message::new(Role::Assistant, result.parts);
    let output_matches_expectation = assistant.text() == expected_text;
    Ok(SdkProbeReport {
        scope: scope.to_owned(),
        completed: true,
        output_matches_expectation,
        output_parts,
        input_tokens: result.usage.input_tokens,
        output_tokens: result.usage.output_tokens,
        resource_cleanup,
    })
}

fn classify_sdk_error(error: norte_core::Error) -> SubqProbeError {
    match error {
        norte_core::Error::Provider(provider) => SubqProbeError::SdkProvider {
            kind: format!("{:?}", provider.kind),
            status: provider.status,
        },
        norte_core::Error::InvalidInput(_)
        | norte_core::Error::Capability { .. }
        | norte_core::Error::Unsupported { .. }
        | norte_core::Error::InvalidId(_) => SubqProbeError::SdkRequest,
        _ => SubqProbeError::SdkTransport,
    }
}

fn incomplete_report(scope: &str, resource_cleanup: Option<String>) -> SdkProbeReport {
    SdkProbeReport {
        scope: scope.to_owned(),
        completed: false,
        output_matches_expectation: false,
        output_parts: 0,
        input_tokens: None,
        output_tokens: None,
        resource_cleanup,
    }
}

async fn delete_conversation(token: &str, id: &str) -> String {
    if !safe_conversation_id(id) {
        return "cleanup_refused_invalid_resource_id".to_owned();
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return "cleanup_client_error".to_owned();
    };
    match client
        .delete(format!("https://api.subq.ai/v1/conversations/{id}"))
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(response) => classify_cleanup_status(response.status()),
        Err(_) => "cleanup_network_failure".to_owned(),
    }
}

fn safe_conversation_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn classify_cleanup_status(status: reqwest::StatusCode) -> String {
    if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
        "conversation_deleted_or_absent".to_owned()
    } else {
        format!("cleanup_http_{}", status.as_u16())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        classify_cleanup_status, classify_sdk_error, incomplete_report, safe_conversation_id,
    };
    use reqwest::StatusCode;

    #[test]
    fn conversation_id_parser_rejects_url_components() {
        assert!(safe_conversation_id("conv_123-abc"));
        assert!(!safe_conversation_id("../other"));
        assert!(!safe_conversation_id(""));
    }

    #[test]
    fn cleanup_status_is_persisted_without_response_body() {
        assert_eq!(
            classify_cleanup_status(StatusCode::NO_CONTENT),
            "conversation_deleted_or_absent"
        );
        assert_eq!(
            classify_cleanup_status(StatusCode::NOT_FOUND),
            "conversation_deleted_or_absent"
        );
        assert_eq!(
            classify_cleanup_status(StatusCode::FORBIDDEN),
            "cleanup_http_403"
        );
    }

    #[test]
    fn incomplete_stream_report_retains_cleanup_outcome() {
        let report = incomplete_report(
            "subq.ai/subq-savant-1.4/openai.responses",
            Some("conversation_deleted_or_absent".to_owned()),
        );
        assert!(!report.completed);
        assert!(!report.output_matches_expectation);
        assert_eq!(
            report.resource_cleanup.as_deref(),
            Some("conversation_deleted_or_absent")
        );
    }

    #[test]
    fn sdk_provider_error_is_classified_without_retaining_provider_message() {
        let error = norte_core::Error::provider(
            norte_core::ProviderError::new(
                norte_core::ProviderErrorKind::InvalidRequest,
                "sensitive provider response detail",
            )
            .with_status(400),
        );
        let classified = classify_sdk_error(error);
        let display = classified.to_string();
        assert!(matches!(
            classified,
            super::SubqProbeError::SdkProvider {
                kind,
                status: Some(400)
            } if kind == "InvalidRequest"
        ));
        assert!(!display.contains("sensitive provider response detail"));
    }
}
