// Regression tests for probe outcome classification and assertions.
use super::{check_structure, classify};

#[test]
fn authentication_and_quota_failures_are_not_unsupported() {
    assert_eq!(classify(401, &[]), "authentication_failure");
    assert_eq!(classify(429, &[]), "rate_limited_indeterminate");
}

#[test]
fn successful_chat_shape_checks_message_and_usage_independently() {
    let value = serde_json::json!({"id":"x","model":"subq-savant-1.4","choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"ok"}}],"usage":{"prompt_tokens":2,"completion_tokens":2,"total_tokens":4}});
    assert_eq!(
        check_structure("/v1/chat/completions", 200, &value),
        vec![
            "response_has_id",
            "model_identity",
            "chat_message_shape",
            "finish_reason",
            "usage_accounting"
        ]
    );
}

#[test]
fn id_alone_is_never_a_successful_contract_observation() {
    let value = serde_json::json!({"id":"x"});
    let checks = check_structure("/v1/chat/completions", 200, &value);
    assert_eq!(checks.len(), 1);
    assert_eq!(classify(200, &checks), "observed_unexpected_shape");
}
