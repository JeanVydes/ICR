//! Applying a proposal to an isolated candidate.
//!
//! The candidate starts as the canonical JSON of the base Registry. Each change
//! is first resolved to a [`SemanticTarget`](authority::SemanticTarget), and
//! authority is decided before any precondition or write:
//!
//! - a knowledge document accepts only the semantic operations;
//! - a path inside a knowledge document is rejected outright;
//! - a structural property accepts `Set` and `Remove`;
//! - an ancestor of knowledge accepts `Set` and `Remove` only when every
//!   knowledge document below it survives byte for byte.
//!
//! The base is never modified, so a failure in any change leaves it intact. The
//! candidate is accepted only after it parses back into a `Registry` and
//! re-validates.

use serde_json::Value;

use crate::{
    integration::{
        ChangeReport, IntegrationError, Mutation, Proposal, Semantics, admission, authority,
        document,
        guard::{check_precondition, validate_candidate, validate_shape},
        mutation_apply,
    },
    registry::Registry,
};

/// Integrates `proposal` against `base`, which is the content of
/// `current_revision`.
///
/// The proposal's declared base may be an earlier known revision: independent
/// changes are then rebased, and each change's own precondition decides whether
/// it still applies.
///
/// # Errors
///
/// Returns [`IntegrationError`] for a malformed proposal, an unknown base, a
/// reused identity, a failed precondition, an unauthorized mutation or an
/// invalid candidate. Nothing is applied in any of those cases.
pub fn integrate(
    base: &Registry,
    proposal: &Proposal,
    current_revision: &crate::identity::RevisionId,
    history: &Semantics,
) -> Result<crate::integration::IntegratedProposal, IntegrationError> {
    validate_shape(proposal)?;
    let base_matches = &proposal.base == current_revision;
    if !base_matches && !history.knows(&proposal.base) {
        return Err(IntegrationError::UnknownBase {
            base: proposal.base.to_string(),
            current: current_revision.to_string(),
        });
    }
    match admission::decide(history, proposal)? {
        admission::Admission::First => {}
        admission::Admission::ExactReplay => {
            return Err(IntegrationError::AlreadyIntegrated {
                id: proposal.id.clone(),
            });
        }
        admission::Admission::ConflictingReuse { admitted } => {
            return Err(IntegrationError::ProposalIdentityReused {
                id: proposal.id.clone(),
                admitted,
                received: history.digest(proposal)?,
            });
        }
    }

    let mut candidate = serde_json::to_value(base).map_err(IntegrationError::Encode)?;
    let mut reports: Vec<ChangeReport> = Vec::with_capacity(proposal.changes.len());
    for change in &proposal.changes {
        let segments = change.target.segments();
        let entity_record = document::get_at(&candidate, &change.target.entity.segments());
        let entity_exists = entity_record.is_some();
        let record = entity_record.cloned().unwrap_or(Value::Null);
        let target = if !entity_exists && change.target.pointer.segments().is_empty() {
            authority::SemanticTarget::Absent { path: Vec::new() }
        } else {
            authority::classify(&record, &change.target.pointer.segments())
        };
        // Authority is decided before the precondition: an unauthorized
        // mutation is reported as such, never as a stale one.
        authorize(&target, &change.mutation)?;
        authorize_creation(&target, &change.mutation)?;
        // Captured evidence is immutable: it is the record a claim's meaning
        // rests on. Rewriting it would silently reinterpret every claim that
        // cites it, so a correction is a new record, never an edit in place.
        let evidence_entity = matches!(
            change.target.entity,
            crate::integration::EntityRef::SourceRevision(_)
                | crate::integration::EntityRef::Observation(_)
        );
        if evidence_entity && entity_exists {
            return Err(IntegrationError::ImmutableEvidence {
                target: change.target.address(),
                mutation: format!("{:?}", change.mutation),
            });
        }
        let current = document::get_at(&candidate, &segments).cloned();
        check_precondition(current.as_ref(), &change.expected, &change.target.address()).map_err(
            |error| match error {
                // The candidate is discarded either way; the reports say what
                // would have been accepted before the failure.
                IntegrationError::StalePrecondition {
                    target,
                    expected,
                    actual,
                    ..
                } => IntegrationError::StalePrecondition {
                    target,
                    expected,
                    actual,
                    accepted: reports.clone(),
                },
                other => other,
            },
        )?;
        let disposition = mutation_apply::apply(
            &mut candidate,
            &segments,
            current.as_ref(),
            &target,
            &change.mutation,
        )?;
        reports.push(ChangeReport {
            target: change.target.clone(),
            disposition,
        });
    }

    let candidate = validate_candidate(candidate)?;
    // The candidate is identified by what it is: the revision it was built
    // against and its canonical content, so an approval cannot be reused for a
    // different result under the same proposal id.
    let document = serde_json::to_value(&candidate).map_err(IntegrationError::Encode)?;
    let identity = crate::identity::CandidateId::new(
        current_revision.clone(),
        crate::canonical::canonical_digest(&document)?,
    );
    Ok(crate::integration::IntegratedProposal {
        id: proposal.id.clone(),
        base_matched: base_matches,
        reports,
        candidate,
        identity,
    })
}

/// Refuses a mutation the target does not authorize.
fn authorize(
    target: &authority::SemanticTarget,
    mutation: &Mutation,
) -> Result<(), IntegrationError> {
    let allowed = match target {
        authority::SemanticTarget::Knowledge { .. } => mutation.is_knowledge_operation(),
        authority::SemanticTarget::KnowledgeInternal { .. } => false,
        authority::SemanticTarget::Ancestor { .. }
        | authority::SemanticTarget::Structural { .. }
        | authority::SemanticTarget::Absent { .. } => {
            matches!(mutation, Mutation::Set { .. } | Mutation::Remove)
        }
    };
    if allowed {
        Ok(())
    } else {
        Err(IntegrationError::UnauthorizedMutation {
            target: target.address(),
            mutation: format!("{mutation:?}"),
        })
    }
}

/// The creation policy for a write to a location that does not exist yet.
///
/// Creating a record or an optional property is a legitimate structural
/// operation, but it is not authority to establish knowledge. A payload that
/// introduces a knowledge document, directly or anywhere below it, must go
/// through the semantic operations instead: there is no existing document to
/// establish over, and admitting it here would let a generic `Set` create
/// established or disputed claims with no knowledge transition.
fn authorize_creation(
    target: &authority::SemanticTarget,
    mutation: &Mutation,
) -> Result<(), IntegrationError> {
    let authority::SemanticTarget::Absent { .. } = target else {
        return Ok(());
    };
    let Mutation::Set { payload } = mutation else {
        return Ok(());
    };
    let value = payload.as_value();
    if contains_established_knowledge(value) {
        Err(IntegrationError::UnauthorizedMutation {
            target: target.address(),
            mutation: "creating a location that holds knowledge requires a semantic operation"
                .to_owned(),
        })
    } else {
        Ok(())
    }
}

/// Detects claims introduced by structural creation while allowing explicit unknown records.
fn contains_established_knowledge(value: &Value) -> bool {
    if authority::is_knowledge_document(value) {
        return value
            .get("state")
            .and_then(Value::as_str)
            .is_some_and(|state| state != "unknown");
    }
    if authority::is_claim_document(value) {
        return true;
    }
    match value {
        Value::Object(fields) => fields.values().any(contains_established_knowledge),
        Value::Array(items) => items.iter().any(contains_established_knowledge),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}
