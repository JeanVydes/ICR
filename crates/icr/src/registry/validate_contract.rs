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
    let Some(surface) = surfaces.get(&contract.surface) else {
        return Err(RegistryError::MissingReference {
            from: format!("contract {id}"),
            to: format!("surface {}", contract.surface),
        });
    };
    // The contract describes one surface: it cannot speak a wire that surface
    // does not.
    if surface.wire != contract.wire.family {
        return Err(RegistryError::WireFamilyMismatch {
            contract: id.clone(),
            surface: contract.surface.clone(),
            contract_wire: contract.wire.family.to_string(),
            surface_wire: surface.wire.to_string(),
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
    // The operations a contract exposes and the ones its wire describes must
    // agree: a listed operation with no route, transport or quirks described is
    // a claim without a source, and a described operation the contract does not
    // list can never be resolved.
    let exposed: std::collections::BTreeSet<norte_types::InferenceOperation> =
        contract.operations.iter().copied().collect();
    let described: std::collections::BTreeSet<norte_types::InferenceOperation> = contract
        .wire
        .operations
        .iter()
        .map(|operation| operation.operation)
        .collect();
    if exposed != described {
        return Err(RegistryError::OperationMismatch {
            contract: id.clone(),
            exposed_only: exposed
                .difference(&described)
                .map(|operation| operation.as_str().to_owned())
                .collect(),
            described_only: described
                .difference(&exposed)
                .map(|operation| operation.as_str().to_owned())
                .collect(),
        });
    }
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
