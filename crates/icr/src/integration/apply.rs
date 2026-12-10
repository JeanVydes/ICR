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
    canonical::canonical_digest,
    integration::{
        ChangeDisposition, ChangeReport, ExpectedState, IntegrationError, KnowledgeOperation,
        Mutation, PROPOSAL_SCHEMA_VERSION, Proposal, Semantics, admission, apply_ancestor,
        authority, document, semantic,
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
        let record = document::get_at(&candidate, &change.target.entity.segments())
            .cloned()
            .unwrap_or(Value::Null);
        let target = authority::classify(&record, &change.target.pointer.segments());
        // Authority is decided before the precondition: an unauthorized
        // mutation is reported as such, never as a stale one.
        authorize(&target, &change.mutation)?;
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
        let disposition = apply(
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
    Ok(crate::integration::IntegratedProposal {
        id: proposal.id.clone(),
        base_matched: base_matches,
        reports,
        candidate,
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
        | authority::SemanticTarget::Structural { .. } => {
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

/// Applies one mutation to the classified target and reports its effect.
fn apply(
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
        authority::SemanticTarget::Structural { .. } => match mutation {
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
            Mutation::Remove => document::remove_at(candidate, segments)
                .map(|_| ChangeDisposition::Applied)
                .map_err(|error| IntegrationError::Rejected {
                    target: segments.join("/"),
                    reason: error.to_string(),
                }),
            other => Err(IntegrationError::UnauthorizedMutation {
                target: segments.join("/"),
                mutation: format!("{other:?}"),
            }),
        },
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
        KnowledgeOperation::Dispute { .. } if before == after => {
            ChangeDisposition::EvidenceConsolidated
        }
        KnowledgeOperation::Dispute { .. } => ChangeDisposition::ConflictRecorded,
        KnowledgeOperation::AttachEvidence { .. } | KnowledgeOperation::Establish { .. }
            if before == after =>
        {
            ChangeDisposition::AlreadyApplied
        }
        KnowledgeOperation::AttachEvidence { .. } | KnowledgeOperation::Establish { .. } => {
            ChangeDisposition::EvidenceConsolidated
        }
        KnowledgeOperation::Resolve { .. }
        | KnowledgeOperation::Supersede { .. }
        | KnowledgeOperation::Correct { .. }
        | KnowledgeOperation::Withdraw { .. } => ChangeDisposition::Applied,
    }
}

/// The structural rules every proposal must satisfy.
fn validate_shape(proposal: &Proposal) -> Result<(), IntegrationError> {
    if proposal.schema_version != PROPOSAL_SCHEMA_VERSION {
        return Err(IntegrationError::UnsupportedSchemaVersion {
            version: proposal.schema_version.clone(),
        });
    }
    if proposal.changes.is_empty() {
        return Err(IntegrationError::Empty);
    }
    for (target, count) in proposal.targets() {
        if count > 1 {
            return Err(IntegrationError::DuplicateTarget { target });
        }
    }
    Ok(())
}

/// Checks the proposer's expected state against the value in the candidate.
fn check_precondition(
    current: Option<&Value>,
    expected: &ExpectedState,
    target: &str,
) -> Result<(), IntegrationError> {
    let matches = match expected {
        ExpectedState::Absent => current.is_none(),
        ExpectedState::Present { digest } => match current {
            Some(value) => canonical_digest(value)? == *digest,
            None => false,
        },
    };
    if matches {
        Ok(())
    } else {
        Err(IntegrationError::StalePrecondition {
            target: target.to_owned(),
            expected: format!("{expected:?}"),
            actual: current.map_or_else(|| "absent".to_owned(), ToString::to_string),
            accepted: Vec::new(),
        })
    }
}

/// Parses and re-validates the candidate document.
fn validate_candidate(candidate: Value) -> Result<Registry, IntegrationError> {
    let registry: Registry = serde_json::from_value(candidate).map_err(IntegrationError::Decode)?;
    Registry::validate(
        registry.providers().clone(),
        registry.models().clone(),
        registry.offerings().clone(),
        registry.surfaces().clone(),
        registry.contracts().clone(),
        registry.evidence().clone(),
    )
    .map_err(IntegrationError::InvalidCandidate)
}
