use super::{classify_cleanup_status, classify_sdk_error, incomplete_report, safe_conversation_id};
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
