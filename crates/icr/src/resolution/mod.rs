//! Resolution: turning validated knowledge into an effective descriptive
//! contract.
//!
//! Resolution is pure with respect to its inputs. It reads an immutable
//! [`Registry`], never the system clock (the caller supplies `as_of`), and never
//! the network. It performs no generic JSON merge and no provider inheritance:
//! every step is an explicit domain rule.
//!
//! The request and result types live in [`contract`]; this module holds the
//! algorithm.

mod contract;
mod outcome;

use norte_types::InferenceOperation;

pub use contract::{CanonicalValue, PropertyProvenance, ResolutionRequest};
pub use outcome::{AmbiguousBinding, NotApplicableReason, ResolutionOutcome, ResolvedContract};

use serde::Serialize;
use thiserror::Error;

use crate::{
    knowledge::Knowledge,
    records::{Contract, QuirkAssertion},
    registry::Registry,
};

/// An invalid resolution request.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ResolutionError {
    /// The requested conditions form an empty validity interval.
    #[error("the requested conditions are invalid: {0}")]
    InvalidConditions(String),
}

/// Resolves one request against a validated Registry.
///
/// # Errors
///
/// Returns [`ResolutionError`] only for an invalid request; a well-formed
/// request that cannot be satisfied returns a
/// [`ResolutionOutcome::NotApplicable`] or [`ResolutionOutcome::Ambiguous`].
pub fn resolve(
    registry: &Registry,
    request: &ResolutionRequest,
) -> Result<ResolutionOutcome, ResolutionError> {
    if request.conditions.validity.is_empty() {
        return Err(ResolutionError::InvalidConditions(
            "the validity interval is empty".to_owned(),
        ));
    }
    let Some((binding, contract)) = applicable_binding(registry, request) else {
        return Ok(match select_binding(registry, request) {
            BindingSelection::Missing(reason) => not_applicable(reason),
            BindingSelection::Found(_) => {
                not_applicable(NotApplicableReason::OutsideApplicability {
                    surface: request.surface.clone(),
                })
            }
        });
    };
    let Some(surface) = registry.surfaces().get(&request.surface) else {
        return Ok(not_applicable(NotApplicableReason::NoBinding {
            surface: request.surface.clone(),
        }));
    };

    let endpoint = route_endpoint(request.operation);
    let route = surface.routes.get(&endpoint).cloned();
    let mut unresolved = Vec::new();
    if matches!(surface.base_url, Knowledge::Unknown) {
        unresolved.push("base url is unknown".to_owned());
    }
    if route
        .as_ref()
        .is_none_or(|route| matches!(route, Knowledge::Unknown))
    {
        unresolved.push(format!("route for {} is unknown", endpoint.as_str()));
    }
    let Some(generation) = &contract.generation else {
        return Ok(not_applicable(NotApplicableReason::UnsupportedOperation {
            operation: request.operation,
        }));
    };
    let quirks = applicable_quirks(contract, request);
    let effective_quirks = crate::records::QuirkKnowledge {
        assertions: quirks.clone(),
    }
    .effective();
    if effective_quirks.is_err() {
        return Ok(ResolutionOutcome::Ambiguous(AmbiguousBinding {
            candidates: vec![binding.contract.clone()],
        }));
    }
    let provenance = provenance(contract, surface, route.as_ref());
    Ok(ResolutionOutcome::Resolved(Box::new(ResolvedContract {
        offering: request.offering.clone(),
        surface: request.surface.clone(),
        contract: binding.contract.clone(),
        model_id: binding.model_id.clone(),
        wire: contract.wire.family.clone(),
        operation: request.operation,
        base_url: surface.base_url.clone(),
        route: route.unwrap_or(Knowledge::Unknown),
        generation: generation.clone(),
        quirks,
        provenance,
        unresolved,
    })))
}

/// How the surface binding was selected.
enum BindingSelection<'a> {
    /// A binding whose contract applies.
    Found((&'a crate::records::OfferingBinding, &'a Contract)),
    /// No binding, with the reason.
    Missing(NotApplicableReason),
}

/// Selects the requested offering's binding for the surface, without evaluating
/// applicability.
fn select_binding<'a>(registry: &'a Registry, request: &ResolutionRequest) -> BindingSelection<'a> {
    let Some(offering) = registry.offerings().get(&request.offering) else {
        return BindingSelection::Missing(NotApplicableReason::UnknownOffering {
            offering: request.offering.clone(),
        });
    };
    let mut bindings = offering
        .bindings
        .iter()
        .filter(|binding| binding.surface == request.surface);
    let Some(binding) = bindings.next() else {
        return BindingSelection::Missing(NotApplicableReason::NoBinding {
            surface: request.surface.clone(),
        });
    };
    let Some(contract) = registry.contracts().get(&binding.contract) else {
        return BindingSelection::Missing(NotApplicableReason::UnknownContract {
            contract: binding.contract.clone(),
        });
    };
    if !contract.operations.contains(&request.operation) {
        return BindingSelection::Missing(NotApplicableReason::UnsupportedOperation {
            operation: request.operation,
        });
    }
    BindingSelection::Found((binding, contract))
}

/// The binding and contract that apply to the request's conditions and time.
fn applicable_binding<'a>(
    registry: &'a Registry,
    request: &ResolutionRequest,
) -> Option<(&'a crate::records::OfferingBinding, &'a Contract)> {
    let BindingSelection::Found((binding, contract)) = select_binding(registry, request) else {
        return None;
    };
    // The requested conditions must be contained by the contract's declared
    // applicability, and the evaluation time must fall inside both intervals.
    let applies = request.conditions.is_within(&contract.applicability)
        && request.conditions.is_valid_at(&request.as_of)
        && contract.applicability.is_valid_at(&request.as_of);
    applies.then_some((binding, contract))
}

/// The property-level provenance of a resolved contract, in canonical order.
fn provenance(
    contract: &Contract,
    surface: &crate::records::ApiSurface,
    route: Option<&Knowledge<String>>,
) -> Vec<PropertyProvenance> {
    let mut provenance = vec![property("surface.base_url", surface.base_url.clone())];
    if let Some(evidence) = contract_evidence(contract) {
        provenance.push(property(
            "contract.operations",
            Knowledge::Established(crate::knowledge::Claim::new(
                serde_json::json!(
                    contract
                        .operations
                        .iter()
                        .map(|operation| operation.as_str())
                        .collect::<Vec<_>>()
                ),
                evidence,
            )),
        ));
    }
    if let Some(route) = route {
        provenance.push(property("surface.route", route.clone()));
    }
    provenance.sort_by(|left, right| left.property.cmp(&right.property));
    provenance
}

/// The endpoint a Norte operation is routed through.
#[must_use]
pub fn route_endpoint(operation: InferenceOperation) -> norte_types::Endpoint {
    match operation {
        InferenceOperation::Embeddings => norte_types::Endpoint::Embedding,
        InferenceOperation::CountTokens => norte_types::Endpoint::CountTokens,
        InferenceOperation::Batch => norte_types::Endpoint::BatchSubmit,
        InferenceOperation::Realtime => norte_types::Endpoint::Realtime,
        InferenceOperation::Rerank => norte_types::Endpoint::Rerank,
        InferenceOperation::ImageGeneration => norte_types::Endpoint::ImageGeneration,
        InferenceOperation::ImageEditing => norte_types::Endpoint::ImageEditing,
        InferenceOperation::Transcription => norte_types::Endpoint::SpeechRecognition,
        InferenceOperation::SpeechSynthesis => norte_types::Endpoint::SpeechSynthesis,
        InferenceOperation::AudioGeneration => norte_types::Endpoint::AudioGeneration,
        InferenceOperation::MusicGeneration => norte_types::Endpoint::MusicGeneration,
        InferenceOperation::VideoGeneration => norte_types::Endpoint::VideoGeneration,
        InferenceOperation::VideoEditing => norte_types::Endpoint::VideoOperation,
        InferenceOperation::Moderation => norte_types::Endpoint::Moderation,
        InferenceOperation::Classification => norte_types::Endpoint::Classification,
        InferenceOperation::Decision => norte_types::Endpoint::Decision,
        // Generation is the inference route, and Norte's operation enum is
        // non-exhaustive: an operation with no dedicated route is described by
        // that same route.
        _ => norte_types::Endpoint::Inference,
    }
}

/// The quirks asserted for this request, with no incompatible pair.
fn applicable_quirks(contract: &Contract, request: &ResolutionRequest) -> Vec<QuirkAssertion> {
    let mut quirks: Vec<QuirkAssertion> = contract
        .quirks
        .assertions
        .iter()
        .filter(|assertion| assertion.surface == request.surface)
        .filter(|assertion| {
            assertion
                .operation
                .is_none_or(|operation| operation == request.operation)
        })
        .filter(|assertion| assertion.scope.is_valid_at(&request.as_of))
        .cloned()
        .collect();
    quirks.sort_by(|left, right| {
        left.deviation
            .value()
            .cmp(right.deviation.value())
            .then_with(|| left.scope.region.cmp(&right.scope.region))
    });
    quirks
}

/// The evidence a contract record carries, from its quirk assertions.
///
/// It is absent when the contract asserts nothing: a record without evidence
/// supports no claim, and the resolver reports that rather than inventing one.
fn contract_evidence(contract: &Contract) -> Option<crate::evidence::EvidenceRefs> {
    let entries: Vec<_> = contract
        .quirks
        .assertions
        .iter()
        .flat_map(|assertion| assertion.deviation.evidence().iter().cloned())
        .collect();
    crate::evidence::EvidenceRefs::new(entries).ok()
}

/// One property and its knowledge.
fn property<T>(name: &str, knowledge: Knowledge<T>) -> PropertyProvenance
where
    T: Serialize + Clone,
{
    let knowledge = match knowledge {
        Knowledge::Unknown => Knowledge::Unknown,
        Knowledge::Established(claim) => Knowledge::Established(crate::knowledge::Claim::new(
            to_canonical(claim.value()),
            claim.evidence().clone(),
        )),
        Knowledge::Disputed(dispute) => {
            let alternatives = dispute.entries().iter().map(|alternative| {
                crate::knowledge::Claim::new(
                    to_canonical(alternative.value()),
                    alternative.evidence().clone(),
                )
            });
            Knowledge::disputed(alternatives).unwrap_or(Knowledge::Unknown)
        }
    };
    PropertyProvenance {
        property: name.to_owned(),
        knowledge,
    }
}

/// A value as canonical JSON.
///
/// A value that cannot be serialized becomes `null` in the provenance listing;
/// it is a presentation detail and never replaces the typed value elsewhere.
fn to_canonical<T: Serialize>(value: &T) -> CanonicalValue {
    CanonicalValue::new(serde_json::to_value(value).unwrap_or(serde_json::Value::Null))
}

/// A not-applicable outcome.
fn not_applicable(reason: NotApplicableReason) -> ResolutionOutcome {
    ResolutionOutcome::NotApplicable(reason)
}
