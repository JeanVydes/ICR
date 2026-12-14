//! Validating descriptive contracts: references, quirks and evidence.

use crate::{
    evidence::EvidenceIndex,
    identity::ContractId,
    records::{Contract, GenerationContract},
    registry::{
        OfferingIndex, RegistryError, SurfaceIndex, check_evidence, check_knowledge_evidence,
        validate_evidence::EvidenceScope,
    },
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
    let mut exposed = std::collections::BTreeSet::new();
    for operation in &contract.operations {
        if !exposed.insert(*operation) {
            return Err(RegistryError::DuplicateOperation {
                contract: id.clone(),
                operation: operation.as_str().to_owned(),
                collection: "operations",
            });
        }
    }
    let mut described = std::collections::BTreeSet::new();
    for operation in &contract.wire.operations {
        if !described.insert(operation.operation) {
            return Err(RegistryError::DuplicateOperation {
                contract: id.clone(),
                operation: operation.operation.as_str().to_owned(),
                collection: "wire.operations",
            });
        }
    }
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
        super::validate_facts::check(operation, contract.generation.as_ref(), &context)?;
        for fact in operation.facts.values() {
            check_knowledge_evidence(fact, evidence, &context)?;
        }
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

pub(super) fn validate_contract_evidence_scopes(
    id: &ContractId,
    contract: &Contract,
    offerings: &OfferingIndex,
    surfaces: &SurfaceIndex,
    evidence: &EvidenceIndex,
) -> Result<(), RegistryError> {
    use crate::registry::validate_evidence::{
        check_evidence_scope, check_knowledge_evidence_scope,
    };
    let evidence_context = format!("contract {id}");
    let scopes = contract_scopes(id, contract, offerings, surfaces);
    for operation in &contract.wire.operations {
        for fact in operation.facts.values() {
            check_knowledge_evidence_scope(fact, evidence, &evidence_context, &scopes)?;
        }
        check_knowledge_evidence_scope(&operation.transport, evidence, &evidence_context, &scopes)?;
        for mode in &operation.execution {
            check_knowledge_evidence_scope(mode, evidence, &evidence_context, &scopes)?;
        }
    }
    for assertion in &contract.quirks.assertions {
        check_evidence_scope(
            assertion.deviation.evidence(),
            evidence,
            &evidence_context,
            &scopes,
        )?;
    }
    if let Some(generation) = &contract.generation {
        check_generation_evidence_scope(generation, evidence, &evidence_context, &scopes)?;
    }
    Ok(())
}

fn contract_scopes(
    id: &ContractId,
    contract: &Contract,
    offerings: &OfferingIndex,
    surfaces: &SurfaceIndex,
) -> Vec<EvidenceScope> {
    let mut scopes = Vec::new();
    for offering in offerings.values() {
        for binding in &offering.bindings {
            if &binding.contract == id {
                scopes.push(EvidenceScope::for_binding(&offering.provider, binding));
            }
        }
    }
    if scopes.is_empty() {
        if let Some(surface) = surfaces.get(&contract.surface) {
            scopes.push(EvidenceScope::for_surface(
                &surface.provider,
                &contract.surface,
            ));
        }
    }
    scopes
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
    for value in generation.structured_outputs.values() {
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

fn check_generation_evidence_scope(
    generation: &GenerationContract,
    evidence: &EvidenceIndex,
    context: &str,
    scopes: &[EvidenceScope],
) -> Result<(), RegistryError> {
    use crate::registry::validate_evidence::check_knowledge_evidence_scope as check;
    for value in generation.input.values().chain(generation.output.values()) {
        check(value, evidence, context, scopes)?;
    }
    for value in generation.structured_outputs.values() {
        check(value, evidence, context, scopes)?;
    }
    check(&generation.tools.calling, evidence, context, scopes)?;
    check(&generation.tools.parallel_calls, evidence, context, scopes)?;
    check(&generation.tools.arguments, evidence, context, scopes)?;
    check(&generation.reasoning.format, evidence, context, scopes)?;
    check(&generation.reasoning.replay, evidence, context, scopes)?;
    check(&generation.reasoning.control, evidence, context, scopes)?;
    check(&generation.streaming.framing, evidence, context, scopes)?;
    check(&generation.streaming.termination, evidence, context, scopes)?;
    check(&generation.streaming.usage, evidence, context, scopes)?;
    check(&generation.limits.context_window, evidence, context, scopes)?;
    check(
        &generation.limits.max_output_tokens,
        evidence,
        context,
        scopes,
    )?;
    Ok(())
}
