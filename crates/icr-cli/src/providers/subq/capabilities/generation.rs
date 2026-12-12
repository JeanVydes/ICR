//! Generation claims supported by passed protocol assertions.

use std::collections::BTreeMap;

use icr::{
    evidence::EvidenceIndex,
    identity::{ContractId, SurfaceId},
    knowledge::{Applicability, Claim, Knowledge},
    records::{
        Contract, GenerationContract, GenerationLimits, ModalityKnowledge, OperationDescription,
        QuirkKnowledge, ReasoningKnowledge, StreamingKnowledge, ToolKnowledge, WireContract,
    },
};
use norte_core::{ModelId, WireFamily};
use norte_types::{
    ExecutionMode, InferenceOperation, Modality, OperationTransport, ReasoningFormat,
    ReasoningReplay, StreamFraming, StreamTermination, StreamUsageMode, ThinkingControl,
    ToolArgumentsFormat,
};

use super::passing_evidence;

pub(super) fn bound_model_ids(
    contract: &Contract,
    reports: &[icr::probe::LiveProbeReport],
    evidence: &EvidenceIndex,
) -> std::collections::BTreeSet<ModelId> {
    let (endpoint, assertions): (&str, &[&str]) = match contract.surface.as_str() {
        "subq/chat" => ("/v1/chat/completions", &["chat_message_shape"]),
        "subq/responses" => (
            "/v1/responses",
            &["responses_output_array", "responses_completed"],
        ),
        _ => return std::collections::BTreeSet::new(),
    };
    reports
        .iter()
        .filter(|report| {
            report.endpoint == endpoint && passing_evidence(report, evidence, assertions).is_some()
        })
        .filter_map(|report| report.model_id.as_deref()?.parse().ok())
        .collect()
}

pub(super) fn generation_contracts(
    reports: &[icr::probe::LiveProbeReport],
    evidence: &EvidenceIndex,
) -> Result<Vec<Contract>, String> {
    let mut grouped = BTreeMap::<String, Vec<&icr::probe::LiveProbeReport>>::new();
    for report in reports.iter().filter(|report| {
        matches!(
            report.endpoint.as_str(),
            "/v1/chat/completions" | "/v1/responses"
        )
    }) {
        grouped
            .entry(report.endpoint.clone())
            .or_default()
            .push(report);
    }
    let mut contracts = Vec::new();
    for reports in grouped.into_values() {
        if let Some(contract) = generation_contract(&reports, evidence)? {
            contracts.push(contract);
        }
    }
    Ok(contracts)
}

#[allow(
    clippy::too_many_lines,
    reason = "contract facts are conservatively assembled from one selected evidence group"
)]
fn generation_contract(
    reports: &[&icr::probe::LiveProbeReport],
    evidence: &EvidenceIndex,
) -> Result<Option<Contract>, String> {
    let Some(primary) = reports.iter().find(|report| {
        let assertions: &[&str] = if report.endpoint == "/v1/responses" {
            &["responses_output_array", "responses_completed"]
        } else {
            &["chat_message_shape"]
        };
        passing_evidence(report, evidence, assertions).is_some()
    }) else {
        return Ok(None);
    };
    let (surface_name, operation) = if primary.endpoint == "/v1/responses" {
        ("subq/responses", InferenceOperation::Generation)
    } else {
        ("subq/chat", InferenceOperation::Generation)
    };
    let surface: SurfaceId = surface_name
        .parse()
        .map_err(|_| "invalid SubQ surface identity".to_owned())?;
    let id: ContractId = format!("{surface_name}/generation")
        .parse()
        .map_err(|_| "invalid SubQ contract identity".to_owned())?;
    let text_assertions = if primary.endpoint == "/v1/responses" {
        &["responses_output_array", "responses_completed"][..]
    } else {
        &["chat_message_shape"][..]
    };
    let Some(text_evidence) = passing_evidence(primary, evidence, text_assertions) else {
        return Ok(None);
    };
    let mut input = ModalityKnowledge::new();
    input.insert(
        Modality::Text,
        Knowledge::Established(Claim::new(true, text_evidence.clone())),
    );
    let mut output = ModalityKnowledge::new();
    output.insert(
        Modality::Text,
        Knowledge::Established(Claim::new(true, text_evidence)),
    );

    let tool_report = reports
        .iter()
        .find(|report| report.probe_id == "subq/raw/chat/tool-call");
    let tool_evidence = tool_report.and_then(|report| {
        passing_evidence(
            report,
            evidence,
            &[
                "tool_call_finish_reason",
                "named_tool_call",
                "valid_tool_arguments",
            ],
        )
    });
    let tools = ToolKnowledge {
        calling: tool_evidence.as_ref().map_or(Knowledge::Unknown, |refs| {
            Knowledge::Established(Claim::new(true, refs.clone()))
        }),
        parallel_calls: Knowledge::Unknown,
        arguments: tool_evidence.map_or(Knowledge::Unknown, |refs| {
            Knowledge::Established(Claim::new(ToolArgumentsFormat::JsonString, refs))
        }),
    };

    let stream_report = reports
        .iter()
        .find(|report| report.probe_id == "subq/raw/chat/stream-termination");
    let stream_evidence = stream_report.and_then(|report| {
        passing_evidence(report, evidence, &["choice_delta_frame", "done_terminator"])
    });
    let streaming = StreamingKnowledge {
        framing: stream_evidence.as_ref().map_or(Knowledge::Unknown, |refs| {
            Knowledge::Established(Claim::new(StreamFraming::Sse, refs.clone()))
        }),
        // Seeing one successful stream end with `[DONE]` establishes that
        // marker for this observation, not that every response requires it.
        termination: Knowledge::<StreamTermination>::Unknown,
        usage: Knowledge::<StreamUsageMode>::Unknown,
    };
    let transport_evidence = passing_evidence(primary, evidence, text_assertions)
        .ok_or_else(|| "primary report lost its passed generation assertions".to_owned())?;
    let unary =
        Knowledge::Established(Claim::new(ExecutionMode::Unary, transport_evidence.clone()));
    let mut execution = vec![unary];
    if let Some(knowledge) = stream_report.and_then(|report| {
        passing_evidence(report, evidence, &["choice_delta_frame", "done_terminator"])
            .map(|refs| Knowledge::Established(Claim::new(ExecutionMode::Stream, refs)))
    }) {
        execution.push(knowledge);
    }
    let wire = WireFamily::new(primary.wire.clone())
        .map_err(|_| "invalid generation wire family".to_owned())?;
    let generation = GenerationContract {
        input,
        output,
        tools,
        reasoning: ReasoningKnowledge {
            format: Knowledge::<ReasoningFormat>::Unknown,
            replay: Knowledge::<ReasoningReplay>::Unknown,
            control: Knowledge::<ThinkingControl>::Unknown,
        },
        streaming,
        limits: GenerationLimits {
            context_window: Knowledge::Unknown,
            max_output_tokens: Knowledge::Unknown,
        },
    };
    Ok(Some(Contract {
        id,
        surface,
        wire: WireContract {
            family: wire,
            operations: vec![OperationDescription {
                operation,
                transport: Knowledge::Established(Claim::new(
                    OperationTransport::Http,
                    transport_evidence,
                )),
                execution,
                request_schema: None,
                response_schema: None,
            }],
        },
        operations: vec![operation],
        applicability: Applicability::default(),
        generation: Some(generation),
        quirks: QuirkKnowledge::default(),
        extensions: BTreeMap::new(),
    }))
}
