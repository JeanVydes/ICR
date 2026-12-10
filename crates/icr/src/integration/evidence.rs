//! Evidence and dispute operations on knowledge documents.
//!
//! A knowledge document is the JSON form of `Knowledge<T>`. These operations
//! change it without ever discarding an alternative or its evidence:
//!
//! - attaching evidence grows one explicitly named alternative;
//! - disputing keeps the existing value as one alternative and adds the
//!   contradictory one;
//! - resolving selects an alternative, explicitly, and keeps its evidence.

use serde_json::Value;

use crate::{evidence::EvidenceRefs, integration::IntegrationError};

/// `knowledge` with `evidence` added to the alternative holding `alternative`.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the target is not a knowledge
/// document, has no claim, or is disputed without an explicit, existing
/// alternative.
pub fn attach(
    knowledge: &Value,
    evidence: &EvidenceRefs,
    alternative: Option<&str>,
) -> Result<Value, IntegrationError> {
    let mut document = knowledge.clone();
    let state = knowledge
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(|| rejected("the target is not a knowledge document"))?;
    match state {
        "unknown" => Err(rejected("unknown knowledge has no claim to support")),
        "established" => {
            if alternative.is_some() {
                return Err(rejected(
                    "an established claim has no alternatives to choose from",
                ));
            }
            let entries = evidence_entries(&mut document, &["evidence"])?;
            extend(entries, evidence);
            Ok(document)
        }
        "disputed" => {
            let index = match alternative {
                Some(alternative) => alternative_index(&document, alternative)?,
                None => {
                    return Err(rejected(
                        "a disputed claim needs the alternative to attach evidence to",
                    ));
                }
            };
            let index = index.to_string();
            let entries = evidence_entries(&mut document, &["alternatives", &index, "evidence"])?;
            extend(entries, evidence);
            Ok(document)
        }
        other => Err(rejected(&format!("unknown knowledge state `{other}`"))),
    }
}

/// `knowledge` with `contradicting` recorded as a dispute.
///
/// An established value becomes a two-alternative dispute that keeps the
/// existing alternative, with its evidence, exactly as it was. An existing
/// dispute gains one more alternative. An equal value consolidates evidence
/// instead of creating a dispute.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] for unknown knowledge or a value that
/// is not a knowledge document.
pub fn dispute(
    knowledge: &Value,
    contradicting: &Value,
    evidence: &EvidenceRefs,
) -> Result<Value, IntegrationError> {
    let mut document = knowledge.clone();
    let state = knowledge
        .get("state")
        .and_then(Value::as_str)
        .ok_or_else(|| rejected("the target is not a knowledge document"))?;
    let established = state == "established";
    let mut alternatives = match state {
        "established" => vec![alternative_of(knowledge)?],
        "disputed" => document
            .get("alternatives")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| rejected("the disputed state has no alternatives"))?,
        "unknown" => {
            return Err(rejected(
                "unknown knowledge cannot be disputed; it has no established alternative",
            ));
        }
        other => return Err(rejected(&format!("unknown knowledge state `{other}`"))),
    };
    if let Some(existing) = alternatives
        .iter_mut()
        .find(|alternative| alternative.get("value") == Some(contradicting))
    {
        // The same value is not a contradiction: consolidate its evidence and
        // leave the knowledge's value as it is.
        let entries = existing
            .get_mut("evidence")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| rejected("the alternative has no evidence list"))?;
        extend(entries, evidence);
        if established {
            // The document holds the claim directly, not through alternatives.
            let entries = document
                .get_mut("evidence")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the claim has no evidence"))?;
            extend(entries, evidence);
            return Ok(document);
        }
        let object = document
            .as_object_mut()
            .ok_or_else(|| rejected("the target is not an object"))?;
        object.insert("alternatives".to_owned(), Value::Array(alternatives));
        return Ok(document);
    }
    alternatives.push(serde_json::json!({
        "value": contradicting,
        "evidence": serde_json::to_value(evidence).map_err(|_| rejected("unencodable evidence"))?,
    }));
    alternatives.sort_by_key(|alternative| alternative.get("value").map(ToString::to_string));
    if alternatives.len() < 2 {
        return Err(rejected("a dispute needs two distinct values"));
    }
    let object = document
        .as_object_mut()
        .ok_or_else(|| rejected("the target is not an object"))?;
    object.insert("state".to_owned(), Value::String("disputed".to_owned()));
    object.remove("value");
    object.remove("evidence");
    object.insert("alternatives".to_owned(), Value::Array(alternatives));
    Ok(document)
}

/// `knowledge` with its dispute resolved to `alternative`.
///
/// The selected alternative keeps its own value and evidence; the resolution's
/// evidence is added to that alternative, so the record of why it was chosen
/// is preserved with the claim it supports.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the target is not a dispute or
/// the alternative does not exist.
pub fn resolve(
    knowledge: &Value,
    alternative: &str,
    evidence: &EvidenceRefs,
) -> Result<Value, IntegrationError> {
    let index = alternative_index(knowledge, alternative)?;
    let selected = knowledge
        .get("alternatives")
        .and_then(Value::as_array)
        .and_then(|alternatives| alternatives.get(index))
        .ok_or_else(|| rejected("the alternative does not exist"))?;
    let mut entries = selected
        .get("evidence")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| rejected("the alternative has no evidence list"))?;
    extend(&mut entries, evidence);
    Ok(serde_json::json!({
        "state": "established",
        "value": selected.get("value").cloned().unwrap_or(Value::Null),
        "evidence": entries,
    }))
}

/// The alternative object of an established claim.
fn alternative_of(knowledge: &Value) -> Result<Value, IntegrationError> {
    Ok(serde_json::json!({
        "value": knowledge.get("value").cloned().ok_or_else(|| rejected("the claim has no value"))?,
        "evidence": knowledge
            .get("evidence")
            .cloned()
            .ok_or_else(|| rejected("the claim has no evidence"))?,
    }))
}

/// The index of the alternative whose canonical value text is `alternative`.
fn alternative_index(knowledge: &Value, alternative: &str) -> Result<usize, IntegrationError> {
    knowledge
        .get("alternatives")
        .and_then(Value::as_array)
        .ok_or_else(|| rejected("the target has no alternatives"))?
        .iter()
        .position(|entry| {
            entry.get("value").map(ToString::to_string).as_deref() == Some(alternative)
        })
        .ok_or_else(|| rejected("no alternative has that value"))
}

/// The mutable evidence array at `path`.
fn evidence_entries<'a>(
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
