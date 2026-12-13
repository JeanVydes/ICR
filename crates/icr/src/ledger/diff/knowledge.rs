//! Comparing knowledge states at their domain boundary.
//!
//! A knowledge property is compared as knowledge: its state transition is one
//! change, a changed value is a value change, and its evidence is compared as
//! an unordered set of references so that an added and a removed reference are
//! both preserved.

use std::collections::BTreeMap;

use crate::{canonical::CanonicalError, evidence::EvidenceRefs, knowledge::Knowledge};

use super::{
    ChangeAddress, SemanticChange,
    sink::{ChangeSink, render},
};

/// How a knowledge transition is named.
#[derive(Clone, Copy)]
pub(super) enum Style {
    /// Report the precise knowledge transition.
    Knowledge,
    /// Report the transition as a lifecycle change, keeping evidence changes.
    Lifecycle,
}

/// The value-level part of a knowledge transition, before it is named.
enum ValueEvent {
    /// Unknown became established.
    UnknownToEstablished(String),
    /// Established became unknown.
    EstablishedToUnknown(String),
    /// Established became disputed.
    EstablishedToDisputed(Vec<String>),
    /// Disputed became established.
    DisputeResolved(String),
    /// An established value changed.
    ClaimValueChanged { before: String, after: String },
    /// An alternative entered a dispute.
    AlternativeAdded(String),
    /// An alternative left a dispute.
    AlternativeRemoved(String),
    /// Any other state transition.
    Other,
}

/// Compares two knowledge states of one property.
pub(super) fn compare<T: serde::Serialize + PartialEq>(
    address: &ChangeAddress,
    before: &Knowledge<T>,
    after: &Knowledge<T>,
    style: Style,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let mut events = Vec::new();
    match (before, after) {
        (Knowledge::Unknown, Knowledge::Unknown) => {}
        (Knowledge::Unknown, Knowledge::Established(claim)) => {
            events.push(ValueEvent::UnknownToEstablished(render(claim.value())?));
        }
        (Knowledge::Established(claim), Knowledge::Unknown) => {
            events.push(ValueEvent::EstablishedToUnknown(render(claim.value())?));
        }
        (Knowledge::Established(_), Knowledge::Disputed(dispute)) => {
            events.push(ValueEvent::EstablishedToDisputed(render_values(
                dispute.entries(),
            )?));
        }
        (Knowledge::Disputed(_), Knowledge::Established(claim)) => {
            events.push(ValueEvent::DisputeResolved(render(claim.value())?));
        }
        (Knowledge::Established(claim), Knowledge::Established(other)) => {
            if claim.value() != other.value() {
                events.push(ValueEvent::ClaimValueChanged {
                    before: render(claim.value())?,
                    after: render(other.value())?,
                });
            }
            compare_evidence(
                &address.with_segments(&["evidence"]),
                claim.evidence(),
                other.evidence(),
                sink,
            )?;
        }
        (Knowledge::Disputed(dispute), Knowledge::Disputed(other)) => {
            compare_disputes(address, dispute, other, sink, &mut events)?;
        }
        (Knowledge::Unknown, Knowledge::Disputed(_))
        | (Knowledge::Disputed(_), Knowledge::Unknown) => events.push(ValueEvent::Other),
    }
    name_events(address, before, after, style, &events, sink)
}

/// Compares two disputes by alternative value, never by position.
fn compare_disputes<T: serde::Serialize + PartialEq>(
    address: &ChangeAddress,
    before: &crate::knowledge::DisputedClaim<T>,
    after: &crate::knowledge::DisputedClaim<T>,
    sink: &mut ChangeSink,
    events: &mut Vec<ValueEvent>,
) -> Result<(), CanonicalError> {
    let before = index_claims(before.entries())?;
    let after = index_claims(after.entries())?;
    for (value, evidence) in &after {
        match before.get(value) {
            Some(previous) => compare_evidence(
                &alternative_evidence_address(address, value),
                previous,
                evidence,
                sink,
            )?,
            None => events.push(ValueEvent::AlternativeAdded(value.clone())),
        }
    }
    for value in before.keys() {
        if !after.contains_key(value) {
            events.push(ValueEvent::AlternativeRemoved(value.clone()));
        }
    }
    Ok(())
}

/// The evidence address of one alternative.
fn alternative_evidence_address(address: &ChangeAddress, value: &str) -> ChangeAddress {
    address.with_segments(&["alternatives", value, "evidence"])
}

/// Compares two evidence collections as unordered sets.
fn compare_evidence(
    address: &ChangeAddress,
    before: &EvidenceRefs,
    after: &EvidenceRefs,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for reference in after.iter().filter(|entry| !before.contains(entry)) {
        sink.push(SemanticChange::EvidenceAdded {
            target: address.clone(),
            evidence: render(reference)?,
        });
    }
    for reference in before.iter().filter(|entry| !after.contains(entry)) {
        sink.push(SemanticChange::EvidenceRemoved {
            target: address.clone(),
            evidence: render(reference)?,
        });
    }
    Ok(())
}

/// Evidence of each alternative, keyed by the alternative's rendered value.
fn index_claims<T: serde::Serialize>(
    entries: &[crate::knowledge::Claim<T>],
) -> Result<BTreeMap<String, &EvidenceRefs>, CanonicalError> {
    entries
        .iter()
        .map(|claim| Ok((render(claim.value())?, claim.evidence())))
        .collect()
}

/// Renders a sequence of claim values.
fn render_values<T: serde::Serialize>(
    claims: &[crate::knowledge::Claim<T>],
) -> Result<Vec<String>, CanonicalError> {
    claims.iter().map(|claim| render(claim.value())).collect()
}

/// Names the collected events according to `style`.
fn name_events<T: serde::Serialize>(
    address: &ChangeAddress,
    before: &Knowledge<T>,
    after: &Knowledge<T>,
    style: Style,
    events: &[ValueEvent],
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    if events.is_empty() {
        return Ok(());
    }
    for event in events {
        if let (Style::Lifecycle, ValueEvent::ClaimValueChanged { before, after }) = (style, event)
        {
            sink.push(SemanticChange::LifecycleChanged {
                target: address.clone(),
                before: before.clone(),
                after: after.clone(),
            });
            continue;
        }
        sink.push(match event {
            ValueEvent::UnknownToEstablished(value) => SemanticChange::UnknownToEstablished {
                target: address.clone(),
                value: value.clone(),
            },
            ValueEvent::EstablishedToUnknown(value) => SemanticChange::EstablishedToUnknown {
                target: address.clone(),
                value: value.clone(),
            },
            ValueEvent::EstablishedToDisputed(alternatives) => {
                SemanticChange::EstablishedToDisputed {
                    target: address.clone(),
                    alternatives: alternatives.clone(),
                }
            }
            ValueEvent::DisputeResolved(value) => SemanticChange::DisputeResolved {
                target: address.clone(),
                value: value.clone(),
            },
            ValueEvent::ClaimValueChanged { before, after } => SemanticChange::ClaimValueChanged {
                target: address.clone(),
                before: before.clone(),
                after: after.clone(),
            },
            ValueEvent::AlternativeAdded(alternative) => SemanticChange::DisputeAlternativeAdded {
                target: address.clone(),
                alternative: alternative.clone(),
            },
            ValueEvent::AlternativeRemoved(alternative) => {
                SemanticChange::DisputeAlternativeRemoved {
                    target: address.clone(),
                    alternative: alternative.clone(),
                }
            }
            ValueEvent::Other => SemanticChange::ValueChanged {
                target: address.clone(),
                before: Some(render(before)?),
                after: Some(render(after)?),
            },
        });
    }
    Ok(())
}
