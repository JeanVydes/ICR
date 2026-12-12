//! Case-specific assertions for live `SubQ` responses.

#[allow(
    clippy::too_many_lines,
    reason = "Keeping related protocol assertions together makes each case easy to audit."
)]
pub(super) fn check(name: &str, status: u16, value: &serde_json::Value) -> Vec<String> {
    let mut result = Vec::new();
    if name.ends_with("unsupported-temperature") || name.ends_with("reasoning-none") {
        let message = value
            .pointer("/error/message")
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                value
                    .pointer("/detail/message")
                    .and_then(serde_json::Value::as_str)
            });
        let expected_parameter = if name.ends_with("unsupported-temperature") {
            "temperature"
        } else {
            "reasoning"
        };
        let names_parameter = message
            .is_some_and(|text| text.to_ascii_lowercase().contains(expected_parameter))
            || value
                .pointer("/error/param")
                .and_then(serde_json::Value::as_str)
                == Some(expected_parameter);
        if status == 400 && names_parameter {
            result.push(format!("precise_rejection:{expected_parameter}"));
        } else if (200..300).contains(&status)
            && value
                .get("id")
                .and_then(serde_json::Value::as_str)
                .is_some()
            && value
                .pointer("/choices/0/message/role")
                .and_then(serde_json::Value::as_str)
                == Some("assistant")
        {
            result.push(format!("parameter_supported:{expected_parameter}"));
        }
        return result;
    }
    if !(200..300).contains(&status) {
        return result;
    }
    match name {
        "subq/raw/chat/reasoning-low" => {
            if value.get("model").and_then(serde_json::Value::as_str) == Some("subq-savant-1.4") {
                result.push("model_identity".to_owned());
            }
            if value
                .pointer("/choices/0/message/role")
                .and_then(serde_json::Value::as_str)
                == Some("assistant")
            {
                result.push("assistant_message".to_owned());
            }
            if value
                .pointer("/usage/completion_tokens_details/reasoning_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some()
            {
                result.push("reasoning_usage".to_owned());
            }
        }
        "subq/raw/chat/output-budget" => {
            if value
                .pointer("/usage/completion_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some_and(|used| used <= 16)
            {
                result.push("completion_within_budget".to_owned());
            }
            if value
                .pointer("/usage/total_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some()
            {
                result.push("usage_reported".to_owned());
            }
        }
        "subq/raw/chat/max-completion-tokens" => {
            if value
                .pointer("/usage/completion_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some_and(|used| used <= 16)
            {
                result.push("completion_within_budget".to_owned());
            }
            if value
                .pointer("/usage/total_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some()
            {
                result.push("usage_reported".to_owned());
            }
        }
        "subq/raw/chat/cache-repeat" => {
            let cached = value
                .pointer("/usage/prompt_tokens_details/cached_tokens")
                .and_then(serde_json::Value::as_u64);
            let input = value
                .pointer("/usage/prompt_tokens")
                .and_then(serde_json::Value::as_u64);
            if let (Some(cached), Some(input)) = (cached, input) {
                if cached <= input {
                    result.push("cache_usage_accounting".to_owned());
                    result.push(if cached > 0 {
                        "cache_hit_observed".to_owned()
                    } else {
                        "cache_hit_not_observed".to_owned()
                    });
                }
            }
        }
        "subq/raw/chat/cache-prime" => {
            if value
                .pointer("/usage/prompt_tokens")
                .and_then(serde_json::Value::as_u64)
                .is_some()
                && value
                    .pointer("/usage/prompt_tokens_details/cached_tokens")
                    .and_then(serde_json::Value::as_u64)
                    .is_some()
            {
                result.push("usage_reported".to_owned());
            }
        }
        "subq/raw/responses/continuation-seed" => {
            if value
                .get("id")
                .and_then(serde_json::Value::as_str)
                .is_some()
            {
                result.push("seed_response_id".to_owned());
            }
            if value
                .pointer("/conversation/id")
                .and_then(serde_json::Value::as_str)
                .is_some()
            {
                result.push("seed_conversation_id".to_owned());
            }
        }
        "subq/raw/chat/tool-call" => {
            if value
                .pointer("/choices/0/finish_reason")
                .and_then(serde_json::Value::as_str)
                == Some("tool_calls")
            {
                result.push("tool_call_finish_reason".to_owned());
            }
            if value
                .pointer("/choices/0/message/tool_calls/0/function/name")
                .and_then(serde_json::Value::as_str)
                == Some("icr_probe_echo")
            {
                result.push("named_tool_call".to_owned());
            }
            if value
                .pointer("/choices/0/message/tool_calls/0/function/arguments")
                .and_then(serde_json::Value::as_str)
                .and_then(|args| serde_json::from_str::<serde_json::Value>(args).ok())
                .is_some_and(|args| {
                    args.get("status").and_then(serde_json::Value::as_str) == Some("ready")
                })
            {
                result.push("valid_tool_arguments".to_owned());
            }
        }
        "subq/raw/chat/structured-output" => {
            let object = value
                .pointer("/choices/0/message/content")
                .and_then(serde_json::Value::as_str)
                .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
            if object.as_ref().is_some_and(serde_json::Value::is_object) {
                result.push("structured_object".to_owned());
            }
            if object.is_some_and(|v| {
                v.get("ok").and_then(serde_json::Value::as_bool) == Some(true)
                    && v.get("count").and_then(serde_json::Value::as_u64) == Some(3)
            }) {
                result.push("structured_values".to_owned());
            }
        }
        "subq/raw/systemone/choice" => {
            if value.get("model").and_then(serde_json::Value::as_str) == Some("subq-snap-1.3") {
                result.push("decision_model".to_owned());
            }
            if value
                .pointer("/answers/route/choice")
                .and_then(serde_json::Value::as_str)
                == Some("blue")
            {
                result.push("named_choice".to_owned());
            }
            if value
                .pointer("/answers/route/probabilities/blue")
                .and_then(serde_json::Value::as_f64)
                .is_some()
            {
                result.push("choice_probability".to_owned());
            }
        }
        _ => {}
    }
    result
}
