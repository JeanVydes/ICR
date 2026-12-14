//! Property-level provenance: what supports each reported property.
//!
//! Evidence belongs to the assertion it supports. A property with no evidence
//! of its own is either unknown or structurally declared; it is never given the
//! evidence of another property.
//!
//! Building a provenance entry is fallible. A value that cannot be rendered as
//! canonical JSON, or a dispute that cannot be reconstructed after that
//! rendering, is a data-integrity problem: it is reported as
//! [`ProvenanceError`], never as `Knowledge::Unknown` and never as an invented
//! placeholder value that would be indistinguishable from real data.

use serde::Serialize;
use thiserror::Error;

use crate::{
    knowledge::{Knowledge, KnowledgeError},
    records::{Contract, GenerationContract, QuirkAssertion},
    resolution::{CanonicalValue, PropertyProvenance},
};

/// Why a property's provenance could not be constructed.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ProvenanceError {
    /// A property value has no JSON representation.
    #[error("the value of `{property}` cannot be represented as JSON")]
    Unrepresentable {
        /// The property whose value failed.
        property: String,
    },
    /// A disputed property lost its alternatives when rendered.
    #[error("the disputed value of `{property}` is not a valid dispute: {source}")]
    InvalidDispute {
        /// The property whose dispute failed.
        property: String,
        /// Why the reconstructed dispute is invalid.
        source: KnowledgeError,
    },
}

/// One property and its knowledge.
///
/// # Errors
///
/// Returns [`ProvenanceError`] when the value cannot be rendered as canonical
/// JSON, or when a dispute no longer holds two distinct alternatives after
/// rendering.
pub fn property<T>(
    name: &str,
    knowledge: Knowledge<T>,
) -> Result<PropertyProvenance, ProvenanceError>
where
    T: Serialize,
{
    let knowledge = match knowledge {
        Knowledge::Unknown => Knowledge::Unknown,
        Knowledge::Established(claim) => Knowledge::Established(crate::knowledge::Claim::new(
            to_canonical(name, claim.value())?,
            claim.evidence().clone(),
        )),
        Knowledge::Disputed(dispute) => {
            let alternatives = dispute
                .entries()
                .iter()
                .map(|alternative| {
                    Ok(crate::knowledge::Claim::new(
                        to_canonical(name, alternative.value())?,
                        alternative.evidence().clone(),
                    ))
                })
                .collect::<Result<Vec<_>, ProvenanceError>>()?;
            Knowledge::disputed(alternatives).map_err(|source| ProvenanceError::InvalidDispute {
                property: name.to_owned(),
                source,
            })?
        }
    };
    Ok(PropertyProvenance {
        property: name.to_owned(),
        knowledge,
        declared: None,
    })
}

/// A value as canonical JSON.
///
/// # Errors
///
/// Returns [`ProvenanceError::Unrepresentable`] when `value` has no JSON form.
/// Nothing is substituted for it: a placeholder would be indistinguishable from
/// a value the records actually hold.
pub fn to_canonical<T: Serialize>(
    property: &str,
    value: &T,
) -> Result<CanonicalValue, ProvenanceError> {
    serde_json::to_value(value)
        .map(CanonicalValue::new)
        .map_err(|_| ProvenanceError::Unrepresentable {
            property: property.to_owned(),
        })
}

/// A structurally declared value: no evidence supports it, because none is
/// needed to state what a record declares.
#[must_use]
pub fn declared(name: &str, value: serde_json::Value) -> PropertyProvenance {
    PropertyProvenance {
        property: name.to_owned(),
        knowledge: Knowledge::Unknown,
        declared: Some(value),
    }
}

/// The property-level provenance of a resolved contract, in canonical order.
///
/// Each entry is either supported by evidence of its own, or structurally
/// declared by the records. Evidence attached to one property is never
/// presented as support for another: the operations a contract lists are
/// declarations of its structure, not claims inferred from quirk evidence.
///
/// The quirk entries are the ones effective for this request, not every
/// assertion the source contract holds: provenance is scoped to what the
/// resolution actually reports.
pub(super) fn provenance(
    contract: &Contract,
    surface: &crate::records::ApiSurface,
    route: Option<&Knowledge<String>>,
    quirks: &[QuirkAssertion],
    generation: Option<&crate::records::GenerationContract>,
    description: Option<&crate::records::OperationDescription>,
) -> Result<Vec<PropertyProvenance>, ProvenanceError> {
    let mut provenance = vec![
        property("surface.base_url", surface.base_url.clone())?,
        declared(
            "contract.operations",
            serde_json::json!(
                contract
                    .operations
                    .iter()
                    .map(|operation| operation.as_str())
                    .collect::<Vec<_>>()
            ),
        ),
        declared("contract.surface", serde_json::json!(contract.surface)),
        declared("contract.wire", serde_json::json!(contract.wire.family)),
    ];
    if let Some(op) = description {
        provenance.push(property(
            "operation_description.transport",
            op.transport.clone(),
        )?);
        for (i, mode) in op.execution.iter().enumerate() {
            provenance.push(property(
                &format!("operation_description.execution/{i}"),
                mode.clone(),
            )?);
        }
        for (id, fact) in &op.facts {
            provenance.push(property(
                &format!("operation_description.facts/{id}"),
                fact.clone(),
            )?);
        }
        for (name, schema) in [
            ("request_schema", &op.request_schema),
            ("response_schema", &op.response_schema),
        ] {
            if let Some(id) = schema {
                provenance.push(declared(
                    &format!("operation_description.{name}"),
                    serde_json::json!(id),
                ));
            }
        }
    }
    if let Some(route) = route {
        provenance.push(property("surface.route", route.clone())?);
    }
    for assertion in quirks {
        let value = to_canonical("contract.quirks", assertion.deviation.value())?;
        let text = crate::canonical::canonical_json(value.as_value()).unwrap_or_default();
        provenance.push(property(
            &format!("contract.quirks/{text}"),
            Knowledge::Established(assertion.deviation.clone()),
        )?);
    }
    if let Some(generation) = generation {
        provenance.extend(generation_provenance(generation)?);
    }
    provenance.sort_by(|left, right| left.property.cmp(&right.property));
    Ok(provenance)
}

/// The wire name of a modality, as the Registry spells it.
fn modality_str(modality: norte::Modality) -> &'static str {
    match modality {
        norte::Modality::Text => "text",
        norte::Modality::Image => "image",
        norte::Modality::Audio => "audio",
        norte::Modality::Video => "video",
        norte::Modality::Document => "document",
        // Norte's modality set is open: a new one is spelled by its JSON form.
        _ => "other",
    }
}

/// The provenance of every knowledge value a generation contract exposes.
fn generation_provenance(
    generation: &GenerationContract,
) -> Result<Vec<PropertyProvenance>, ProvenanceError> {
    let mut provenance = Vec::new();
    for (modality, value) in &generation.input {
        provenance.push(property(
            &format!("generation.input/{}", modality_str(*modality)),
            value.clone(),
        )?);
    }
    for (modality, value) in &generation.output {
        provenance.push(property(
            &format!("generation.output/{}", modality_str(*modality)),
            value.clone(),
        )?);
    }
    for (mode, support) in &generation.structured_outputs {
        let key = serde_json::to_value(mode).map_err(|_| ProvenanceError::Unrepresentable {
            property: "generation.structured_outputs".to_owned(),
        })?;
        let key = key
            .as_str()
            .ok_or_else(|| ProvenanceError::Unrepresentable {
                property: "generation.structured_outputs".to_owned(),
            })?;
        provenance.push(property(
            &format!("generation.structured_outputs/{key}"),
            support.clone(),
        )?);
    }
    provenance.push(property(
        "generation.tools.calling",
        generation.tools.calling.clone(),
    )?);
    provenance.push(property(
        "generation.tools.parallel_calls",
        generation.tools.parallel_calls.clone(),
    )?);
    provenance.push(property(
        "generation.tools.arguments",
        generation.tools.arguments.clone(),
    )?);
    provenance.push(property(
        "generation.reasoning.format",
        generation.reasoning.format.clone(),
    )?);
    provenance.push(property(
        "generation.reasoning.replay",
        generation.reasoning.replay.clone(),
    )?);
    provenance.push(property(
        "generation.reasoning.control",
        generation.reasoning.control.clone(),
    )?);
    provenance.push(property(
        "generation.streaming.framing",
        generation.streaming.framing.clone(),
    )?);
    provenance.push(property(
        "generation.streaming.termination",
        generation.streaming.termination.clone(),
    )?);
    provenance.push(property(
        "generation.streaming.usage",
        generation.streaming.usage.clone(),
    )?);
    provenance.push(property(
        "generation.limits.context_window",
        generation.limits.context_window.clone(),
    )?);
    provenance.push(property(
        "generation.limits.max_output_tokens",
        generation.limits.max_output_tokens.clone(),
    )?);
    Ok(provenance)
}
