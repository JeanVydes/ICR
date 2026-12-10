//! The semantic operations on knowledge documents.
//!
//! These are the only way knowledge changes. Each has an explicit transition,
//! and none of them discards an alternative or its evidence silently:
//!
//! | Operation | From | To |
//! | --- | --- | --- |
//! | `Establish` | Unknown, or the same established value | Established |
//! | `Dispute` | Established or Disputed | Disputed, keeping every alternative |
//! | `AttachEvidence` | Established, or one named alternative | Same value, more evidence |
//! | `Resolve` | Disputed, one named alternative | Established, with that evidence |
//! | `Supersede` | Established or Disputed | Established, explicitly replacing |
//! | `Correct` | Established | Established, explicitly corrected |
//! | `Withdraw` | Established or Disputed | Unknown, explicitly |
//!
//! Supersede, Correct, Resolve and Withdraw are the authorized ways to discard
//! an alternative; a generic property write can never do it.

use serde_json::Value;

use crate::{
    evidence::EvidenceRefs,
    integration::{
        IntegrationError,
        knowledge_document::{
            alternative, alternative_index, alternative_of, alternatives, established,
            evidence_entries, extend, rejected, state,
        },
    },
};

/// An explicit change to one knowledge document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KnowledgeOperation {
    /// Establish knowledge that is unknown, or reaffirm it with more evidence.
    Establish {
        /// The value.
        value: Value,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Record a contradictory value, keeping the existing ones.
    Dispute {
        /// The contradictory value.
        value: Value,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Add evidence to a claim or to one named alternative.
    AttachEvidence {
        /// The evidence.
        evidence: EvidenceRefs,
        /// The alternative, by canonical value text, when disputed.
        alternative: Option<String>,
    },
    /// End a dispute by selecting an existing alternative.
    Resolve {
        /// The selected alternative, by canonical value text.
        alternative: String,
        /// Evidence for the decision.
        evidence: EvidenceRefs,
    },
    /// Replace knowledge with a newer value.
    Supersede {
        /// The new value.
        value: Value,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Correct an established value.
    Correct {
        /// The corrected value.
        value: Value,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Withdraw knowledge, leaving it unknown.
    Withdraw {
        /// Evidence for the withdrawal.
        evidence: EvidenceRefs,
    },
}

impl KnowledgeOperation {
    /// The evidence the operation supplies.
    #[must_use]
    pub const fn evidence(&self) -> Option<&EvidenceRefs> {
        match self {
            Self::Establish { evidence, .. }
            | Self::Dispute { evidence, .. }
            | Self::AttachEvidence { evidence, .. }
            | Self::Resolve { evidence, .. }
            | Self::Supersede { evidence, .. }
            | Self::Correct { evidence, .. }
            | Self::Withdraw { evidence } => Some(evidence),
        }
    }
}

/// Applies `operation` to `knowledge`.
///
/// # Errors
///
/// Returns [`IntegrationError::Rejected`] when the operation does not apply to
/// the current state, such as establishing over a dispute or resolving
/// knowledge that is not disputed.
pub fn apply(knowledge: &Value, operation: &KnowledgeOperation) -> Result<Value, IntegrationError> {
    let state = state(knowledge)?;
    match operation {
        KnowledgeOperation::Establish { value, evidence } => {
            establish(knowledge, state, value, evidence)
        }
        KnowledgeOperation::Dispute { value, evidence } => {
            dispute(knowledge, state, value, evidence)
        }
        KnowledgeOperation::AttachEvidence {
            evidence,
            alternative,
        } => attach(knowledge, state, evidence, alternative.as_deref()),
        KnowledgeOperation::Resolve {
            alternative,
            evidence,
        } => resolve(knowledge, state, alternative, evidence),
        KnowledgeOperation::Supersede { value, evidence } => replace(state, value, evidence, false),
        KnowledgeOperation::Correct { value, evidence } => replace(state, value, evidence, true),
        KnowledgeOperation::Withdraw { .. } => Ok(withdraw(knowledge, state)),
    }
}

/// Unknown becomes established; an equal established value gains evidence.
fn establish(
    knowledge: &Value,
    state: &str,
    value: &Value,
    evidence: &EvidenceRefs,
) -> Result<Value, IntegrationError> {
    match state {
        "unknown" => Ok(established(value, evidence)),
        "established" if knowledge.get("value") == Some(value) => {
            let mut document = knowledge.clone();
            let entries = document
                .get_mut("evidence")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the claim has no evidence list"))?;
            extend(entries, evidence);
            Ok(document)
        }
        "established" => Err(rejected(
            "the claim is already established with another value: dispute or supersede it",
        )),
        "disputed" => Err(rejected(
            "the claim is disputed: attach evidence to an alternative or resolve it",
        )),
        other => Err(rejected(&format!("unknown knowledge state `{other}`"))),
    }
}

/// Records a contradictory value, keeping every existing alternative.
fn dispute(
    knowledge: &Value,
    state: &str,
    value: &Value,
    evidence: &EvidenceRefs,
) -> Result<Value, IntegrationError> {
    let mut entries = match state {
        "established" => vec![alternative_of(knowledge)?],
        "disputed" => alternatives(knowledge)?,
        "unknown" => {
            return Err(rejected(
                "unknown knowledge has no claim to dispute: establish it first",
            ));
        }
        other => return Err(rejected(&format!("unknown knowledge state `{other}`"))),
    };
    if let Some(existing) = entries
        .iter_mut()
        .find(|entry| entry.get("value") == Some(value))
    {
        // The same value is not a contradiction: consolidate its evidence and
        // keep the knowledge as it is.
        let evidence_list = existing
            .get_mut("evidence")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| rejected("the alternative has no evidence list"))?;
        extend(evidence_list, evidence);
        let mut document = knowledge.clone();
        if state == "established" {
            let entries = document
                .get_mut("evidence")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| rejected("the claim has no evidence list"))?;
            extend(entries, evidence);
        } else {
            let object = document
                .as_object_mut()
                .ok_or_else(|| rejected("the target is not an object"))?;
            object.insert("alternatives".to_owned(), Value::Array(entries));
        }
        return Ok(document);
    }
    entries.push(alternative(value, evidence));
    entries.sort_by_key(crate::integration::knowledge_document::canonical_text);
    if entries.len() < 2 {
        return Err(rejected("a dispute needs two distinct values"));
    }
    Ok(serde_json::json!({
        "state": "disputed",
        "alternatives": entries,
    }))
}

/// Adds evidence to a claim or to one named alternative.
fn attach(
    knowledge: &Value,
    state: &str,
    evidence: &EvidenceRefs,
    alternative: Option<&str>,
) -> Result<Value, IntegrationError> {
    let mut document = knowledge.clone();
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
            let named = alternative
                .ok_or_else(|| rejected("a disputed claim needs the alternative to attach to"))?;
            let index = alternative_index(&document, named)?.to_string();
            let entries = evidence_entries(&mut document, &["alternatives", &index, "evidence"])?;
            extend(entries, evidence);
            Ok(document)
        }
        other => Err(rejected(&format!("unknown knowledge state `{other}`"))),
    }
}

/// Ends a dispute by selecting an existing alternative.
fn resolve(
    knowledge: &Value,
    state: &str,
    alternative: &str,
    evidence: &EvidenceRefs,
) -> Result<Value, IntegrationError> {
    if state != "disputed" {
        return Err(rejected("only disputed knowledge can be resolved"));
    }
    let index = alternative_index(knowledge, alternative)?;
    let selected = alternatives(knowledge)?
        .into_iter()
        .nth(index)
        .ok_or_else(|| rejected("the alternative does not exist"))?;
    let mut entries = selected
        .get("evidence")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| rejected("the alternative has no evidence list"))?;
    extend(&mut entries, evidence);
    let value = selected
        .get("value")
        .ok_or_else(|| rejected("the alternative has no value"))?;
    Ok(serde_json::json!({
        "state": "established",
        "value": value,
        "evidence": entries,
    }))
}

/// Replaces established or disputed knowledge with one established value.
///
/// A correction requires an established claim; a supersession accepts either.
fn replace(
    state: &str,
    value: &Value,
    evidence: &EvidenceRefs,
    correction: bool,
) -> Result<Value, IntegrationError> {
    match (state, correction) {
        ("established", _) | ("disputed", false) => {}
        ("disputed", true) => {
            return Err(rejected(
                "a dispute is corrected by resolving it, not by correcting a value",
            ));
        }
        _ => return Err(rejected("there is no knowledge to replace")),
    }
    Ok(established(value, evidence))
}

/// Explicit withdrawal to unknown.
fn withdraw(knowledge: &Value, state: &str) -> Value {
    if state == "unknown" {
        return knowledge.clone();
    }
    serde_json::json!({ "state": "unknown" })
}
