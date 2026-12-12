use super::*;

#[test]
fn candidate_capabilities_use_only_passed_raw_assertions() -> Result<(), Box<dyn std::error::Error>>
{
    let reports = vec![
        report(
            1,
            "subq/raw/chat/basic",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["chat_message_shape"],
            &["chat_message_shape"],
            "observed_expected_shape",
            200,
        ),
        report(
            2,
            "subq/raw/chat/tool-call",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
            "observed_expected_contract",
            200,
        ),
        report(
            3,
            "subq/raw/chat/stream-termination",
            "/v1/chat/completions",
            "openai.chat",
            Some("subq-savant-1.4"),
            &["choice_delta_frame", "done_terminator"],
            &["choice_delta_frame", "done_terminator"],
            "observed_expected_contract",
            200,
        ),
    ];
    let proposal = candidate_proposal(&reports)?;
    let contract = contract_payload(&proposal, "subq/chat")?;
    let generation = &contract["generation"];
    assert_eq!(generation["input"]["text"]["state"], "established");
    assert!(
        generation["input"]["text"]["value"]
            .as_bool()
            .is_some_and(|value| value)
    );
    assert_eq!(generation["output"]["text"]["state"], "established");
    assert!(
        generation["tools"]["calling"]["value"]
            .as_bool()
            .is_some_and(|value| value)
    );
    assert_eq!(generation["tools"]["arguments"]["value"], "json_string");
    assert_eq!(generation["streaming"]["framing"]["value"], "sse");
    assert_eq!(generation["streaming"]["termination"]["state"], "unknown");
    assert_eq!(generation["reasoning"]["format"]["state"], "unknown");
    assert_eq!(
        generation["limits"]["max_output_tokens"]["state"],
        "unknown"
    );
    Ok(())
}
