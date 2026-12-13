//! Applying one classified mutation, and naming its actual effect.
//!
//! The authority has already decided what a target may accept. This module
//! performs the write and reports what really happened: a change's meaning
//! comes from the resulting document, not from the requested variant alone.

use serde_json::Value;

use crate::integration::{
    ChangeDisposition, IntegrationError, KnowledgeOperation, Mutation, apply_ancestor, authority,
    document, semantic,
};

/// Applies one mutation to the classified target and reports its effect.
pub(super) fn apply(
    candidate: &mut Value,
    segments: &[String],
    current: Option<&Value>,
    target: &authority::SemanticTarget,
    mutation: &Mutation,
) -> Result<ChangeDisposition, IntegrationError> {
    match target {
        authority::SemanticTarget::Knowledge { path } => {
            apply_knowledge(candidate, segments, current, path, mutation)
        }
        authority::SemanticTarget::KnowledgeInternal { .. } => {
            Err(IntegrationError::UnauthorizedMutation {
                target: target.address(),
                mutation: format!("{mutation:?}"),
            })
        }
        authority::SemanticTarget::Ancestor {
            knowledge_below, ..
        } => apply_ancestor(candidate, segments, current, knowledge_below, mutation)
            .map(|()| ChangeDisposition::Applied),
        authority::SemanticTarget::Structural { .. } => {
            apply_structural(candidate, segments, current, mutation, true)
        }
        authority::SemanticTarget::Absent { .. } => {
            apply_structural(candidate, segments, current, mutation, false)
        }
    }
}

/// Applies a write to a location with no knowledge inside it.
///
/// `exists` says whether the location is already there: a removal of an
/// absent location is a rejection, not a silent success.
fn apply_structural(
    candidate: &mut Value,
    segments: &[String],
    current: Option<&Value>,
    mutation: &Mutation,
    exists: bool,
) -> Result<ChangeDisposition, IntegrationError> {
    match mutation {
        Mutation::Set { payload } => {
            if current == Some(payload.as_value()) {
                return Ok(ChangeDisposition::AlreadyApplied);
            }
            document::set_at(candidate, segments, payload.as_value().clone())
                .map(|()| ChangeDisposition::Applied)
                .map_err(|error| IntegrationError::Rejected {
                    target: segments.join("/"),
                    reason: error.to_string(),
                })
        }
        Mutation::Remove if exists => document::remove_at(candidate, segments)
            .map(|_| ChangeDisposition::Applied)
            .map_err(|error| IntegrationError::Rejected {
                target: segments.join("/"),
                reason: error.to_string(),
            }),
        Mutation::Remove => Err(IntegrationError::Rejected {
            target: segments.join("/"),
            reason: "the target does not exist".to_owned(),
        }),
        other => Err(IntegrationError::UnauthorizedMutation {
            target: segments.join("/"),
            mutation: format!("{other:?}"),
        }),
    }
}

/// Applies a semantic operation to the knowledge document at `segments`.
fn apply_knowledge(
    candidate: &mut Value,
    segments: &[String],
    current: Option<&Value>,
    path: &[String],
    mutation: &Mutation,
) -> Result<ChangeDisposition, IntegrationError> {
    let value = current.ok_or_else(|| IntegrationError::Rejected {
        target: path.join("/"),
        reason: "the knowledge target does not exist".to_owned(),
    })?;
    let operation =
        mutation
            .knowledge_operation()
            .ok_or_else(|| IntegrationError::UnauthorizedMutation {
                target: format!("/{}", path.join("/")),
                mutation: format!("{mutation:?}"),
            })?;
    let updated = semantic::apply(value, &operation)?;
    let disposition = disposition(&operation, value, &updated);
    document::set_at(candidate, segments, updated)
        .map(|()| disposition)
        .map_err(|error| IntegrationError::Rejected {
            target: segments.join("/"),
            reason: error.to_string(),
        })
}

/// The disposition of a completed semantic operation, from its actual effect.
fn disposition(operation: &KnowledgeOperation, before: &Value, after: &Value) -> ChangeDisposition {
    match operation {
        // A no-op is a no-op whatever the operation: the document is the same.
        _ if before == after => ChangeDisposition::AlreadyApplied,
        // A dispute only records a contradiction when it leaves more than one
        // alternative: disputing an already-held value just adds evidence.
        KnowledgeOperation::Dispute { .. } if is_single_claim(after) => {
            ChangeDisposition::EvidenceConsolidated
        }
        KnowledgeOperation::Dispute { .. } => ChangeDisposition::ConflictRecorded,
        // Establishing unknown knowledge and reaffirming an established value
        // are different outcomes, distinguished by what was there before.
        KnowledgeOperation::Establish { .. } if was_unknown(before) => {
            ChangeDisposition::Established
        }
        KnowledgeOperation::Establish { .. } | KnowledgeOperation::AttachEvidence { .. } => {
            ChangeDisposition::EvidenceConsolidated
        }
        KnowledgeOperation::Resolve { .. } => ChangeDisposition::DisputeResolved,
        KnowledgeOperation::Supersede { .. } => ChangeDisposition::Superseded,
        KnowledgeOperation::Correct { .. } => ChangeDisposition::Corrected,
        KnowledgeOperation::Withdraw { .. } => ChangeDisposition::Withdrawn,
    }
}

/// Whether a knowledge document holds exactly one claim.
///
/// A disputed document holds alternatives; an established or unknown one does
/// not, so this identifies a dispute that consolidated instead of conflicting.
fn is_single_claim(document: &Value) -> bool {
    document.get("state").and_then(Value::as_str) != Some("disputed")
}

/// Whether a knowledge document is in the unknown state.
fn was_unknown(document: &Value) -> bool {
    document.get("state").and_then(Value::as_str) == Some("unknown")
}
