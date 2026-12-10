//! Validating descriptive contracts: references, quirks and evidence.

use crate::{
    evidence::EvidenceIndex,
    identity::ContractId,
    records::{Contract, GenerationContract},
    registry::{RegistryError, SurfaceIndex, check_evidence, check_knowledge_evidence},
};

/// Checks one descriptive contract: its surface exists, its quirks are
/// compatible, and its knowledge cites existing evidence.
///
/// # Errors
///
/// Returns a [`RegistryError`] for a missing surface, an incompatible quirk
/// pair, or a missing evidence reference.
pub fn validate_contract(
    id: &ContractId,
    contract: &Contract,
    surfaces: &SurfaceIndex,
    evidence: &EvidenceIndex,
) -> Result<(), RegistryError> {
    if !surfaces.contains_key(&contract.surface) {
        return Err(RegistryError::MissingReference {
            from: format!("contract {id}"),
            to: format!("surface {}", contract.surface),
        });
    }
    // Only a structurally inconsistent declaration is invalid. Overlapping
    // incompatible scopes are preserved as disputed knowledge.
    if let Some(conflict) = contract.quirks.structural_inconsistency() {
        return Err(RegistryError::IncompatibleQuirks {
            contract: id.clone(),
            detail: conflict.to_string(),
        });
    }
    let context = format!("contract {id}");
    for operation in &contract.wire.operations {
        check_knowledge_evidence(&operation.transport, evidence, &context)?;
        for mode in &operation.execution {
            check_knowledge_evidence(mode, evidence, &context)?;
        }
    }
    for assertion in &contract.quirks.assertions {
        check_evidence(assertion.deviation.evidence(), evidence, &context)?;
    }
    if let Some(generation) = &contract.generation {
        check_generation_evidence(generation, evidence, &context)?;
    }
    Ok(())
}

/// Checks the evidence of every knowledge value in a generation contract.
fn check_generation_evidence(
    generation: &GenerationContract,
    evidence: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    for value in generation.input.values().chain(generation.output.values()) {
        check_knowledge_evidence(value, evidence, context)?;
    }
    check_knowledge_evidence(&generation.tools.calling, evidence, context)?;
    check_knowledge_evidence(&generation.tools.parallel_calls, evidence, context)?;
    check_knowledge_evidence(&generation.tools.arguments, evidence, context)?;
    check_knowledge_evidence(&generation.reasoning.format, evidence, context)?;
    check_knowledge_evidence(&generation.reasoning.replay, evidence, context)?;
    check_knowledge_evidence(&generation.reasoning.control, evidence, context)?;
    check_knowledge_evidence(&generation.streaming.framing, evidence, context)?;
    check_knowledge_evidence(&generation.streaming.termination, evidence, context)?;
    check_knowledge_evidence(&generation.streaming.usage, evidence, context)?;
    check_knowledge_evidence(&generation.limits.context_window, evidence, context)?;
    check_knowledge_evidence(&generation.limits.max_output_tokens, evidence, context)?;
    Ok(())
}
