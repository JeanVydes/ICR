//! Shared helpers for reading and writing knowledge documents.
//!
//! A knowledge document is the JSON form of `Knowledge<T>`: a tagged state
//! with one claim, or several alternatives. These helpers never discard an
//! alternative or its evidence.

use serde_json::Value;

use crate::{evidence::EvidenceRefs, integration::IntegrationError};

/// The canonical text of a value, used to name alternatives and order evidence.
#[must_use]
pub fn canonical_text(value: &Value) -> String {
    crate::canonical::canonical_json(value).unwrap_or_default()
}

/// The state tag of a knowledge document.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the value is not a knowledge
/// document.
pub fn state(knowledge: &Value) -> Result<&str, IntegrationError> {
    knowledge
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(|| rejected("the target is not a knowledge document"))
}

/// An established knowledge document.
#[must_use]
pub fn established(value: &Value, evidence: &EvidenceRefs) -> Value {
    serde_json::json!({
        "state": "established",
        "value": value,
        "evidence": evidence,
    })
}

/// One alternative holding `value` and `evidence`.
#[must_use]
pub fn alternative(value: &Value, evidence: &EvidenceRefs) -> Value {
    serde_json::json!({ "value": value, "evidence": evidence })
}

/// The alternatives of a disputed document.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when there are none.
pub fn alternatives(knowledge: &Value) -> Result<Vec<Value>, IntegrationError> {
    knowledge
        .get("alternatives")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| rejected("the disputed state has no alternatives"))
}

/// The alternative object of an established claim.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the claim lacks a value or
/// well-formed evidence.
pub fn alternative_of(knowledge: &Value) -> Result<Value, IntegrationError> {
    let evidence: EvidenceRefs = serde_json::from_value(
        knowledge
            .get("evidence")
            .cloned()
            .ok_or_else(|| rejected("the claim has no evidence"))?,
    )
    .map_err(|_| rejected("the claim's evidence is malformed"))?;
    Ok(alternative(
        knowledge
            .get("value")
            .ok_or_else(|| rejected("the claim has no value"))?,
        &evidence,
    ))
}

/// The index of the alternative whose canonical value text is `alternative`.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when no alternative matches.
pub fn alternative_index(knowledge: &Value, alternative: &str) -> Result<usize, IntegrationError> {
    knowledge
        .get("alternatives")
        .and_then(Value::as_array)
        .ok_or_else(|| rejected("the target has no alternatives"))?
        .iter()
        .position(|entry| entry.get("value").map(canonical_text).as_deref() == Some(alternative))
        .ok_or_else(|| rejected("no alternative has that value"))
}

/// The mutable evidence array at `path`.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the path does not lead to a list.
pub fn evidence_entries<'a>(
    document: &'a mut Value,
    path: &[&str],
) -> Result<&'a mut Vec<Value>, IntegrationError> {
    let mut current = document;
    for segment in path {
        current = match segment.parse::<usize>() {
            Ok(index) => current
                .get_mut(index)
                .ok_or_else(|| rejected("the alternative does not exist"))?,
            Err(_) => current
                .get_mut(*segment)
                .ok_or_else(|| rejected("the knowledge document is missing a field"))?,
        };
    }
    current
        .as_array_mut()
        .ok_or_else(|| rejected("the evidence is not a list"))
}

/// Appends evidence entries that are not already present, in canonical order.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when a reference cannot be encoded:
/// dropping it would lose evidence, and inventing a placeholder would fabricate
/// one.
pub fn extend(entries: &mut Vec<Value>, evidence: &EvidenceRefs) -> Result<(), IntegrationError> {
    for reference in evidence.iter() {
        let value = serde_json::to_value(reference)
            .map_err(|_| rejected("an evidence reference has no JSON form"))?;
        if !entries.contains(&value) {
            entries.push(value);
        }
    }
    entries.sort_by_key(canonical_text);
    Ok(())
}

/// A rejection with a reason.
#[must_use]
pub fn rejected(reason: &str) -> IntegrationError {
    IntegrationError::Rejected {
        target: "knowledge".to_owned(),
        reason: reason.to_owned(),
    }
}
