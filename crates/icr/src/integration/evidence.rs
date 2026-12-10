//! Attaching evidence to knowledge without duplicating an equal claim.
//!
//! The value is kept exactly as it was; only the evidence of the alternative
//! holding that value grows. A value that is not an established or disputed
//! knowledge state is rejected, since there is no claim to support.

use serde_json::Value;

use crate::{evidence::EvidenceRefs, integration::IntegrationError};

/// `knowledge` with `evidence` added to the alternative holding its value.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the target is not a knowledge
/// document, or has no alternative to attach evidence to.
pub fn attach(knowledge: &Value, evidence: &EvidenceRefs) -> Result<Value, IntegrationError> {
    let mut document = knowledge.clone();
    let state = document
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(|| rejected("the target is not a knowledge document"))?;
    match state {
        "unknown" => Err(rejected("unknown knowledge has no claim to support")),
        "established" => {
            let entries = document
                .get_mut("evidence")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the established state has no evidence list"))?;
            extend(entries, evidence);
            Ok(document)
        }
        "disputed" => {
            let alternatives = document
                .get_mut("alternatives")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the disputed state has no alternatives"))?;
            let Some(alternative) = alternatives.first_mut() else {
                return Err(rejected("the disputed state has no alternatives"));
            };
            let entries = alternative
                .get_mut("evidence")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the alternative has no evidence list"))?;
            extend(entries, evidence);
            Ok(document)
        }
        other => Err(rejected(&format!("unknown knowledge state `{other}`"))),
    }
}

/// Appends evidence entries that are not already present.
fn extend(entries: &mut Vec<Value>, evidence: &EvidenceRefs) {
    for reference in evidence.iter() {
        let Ok(value) = serde_json::to_value(reference) else {
            continue;
        };
        if !entries.contains(&value) {
            entries.push(value);
        }
    }
    entries.sort_by_key(ToString::to_string);
}

/// A rejection with a reason.
fn rejected(reason: &str) -> IntegrationError {
    IntegrationError::Rejected {
        target: "evidence".to_owned(),
        reason: reason.to_owned(),
    }
}
