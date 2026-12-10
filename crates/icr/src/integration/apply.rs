//! Applying a proposal to an isolated candidate.
//!
//! The candidate starts as the canonical JSON of the base Registry. Changes are
//! applied to that copy only, and the result is accepted only after it parses
//! back into a `Registry` and re-validates: a failed change leaves the base
//! untouched because the base is never modified.

use serde_json::Value;

use crate::{
    canonical::canonical_digest,
    integration::{
        ChangeDisposition, ChangeReport, ExpectedState, IntegrationError, Mutation,
        PROPOSAL_SCHEMA_VERSION, Proposal, document,
    },
    registry::Registry,
};

/// Integrates `proposal` against `base`.
///
/// # Errors
///
/// Returns [`IntegrationError`] for a malformed proposal, a failed
/// precondition, a rejected change or an invalid candidate. Nothing is applied
/// in any of those cases.
pub fn integrate(
    base: &Registry,
    proposal: &Proposal,
    already_integrated: &[crate::integration::ProposalId],
) -> Result<crate::integration::IntegratedProposal, IntegrationError> {
    validate_shape(proposal)?;
    if already_integrated.contains(&proposal.id) {
        return Err(IntegrationError::AlreadyIntegrated {
            id: proposal.id.clone(),
        });
    }
    let mut candidate = serde_json::to_value(base).map_err(|error| {
        IntegrationError::InvalidCandidate(crate::registry::RegistryError::Malformed {
            path: std::path::PathBuf::from("<in memory>"),
            source: error,
        })
    })?;
    let mut reports = Vec::with_capacity(proposal.changes.len());
    for change in &proposal.changes {
        let disposition = apply_change(&mut candidate, change).map_err(|error| match error {
            // The candidate is discarded either way; the reports say what would
            // have been accepted before the failure.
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
        })?;
        reports.push(ChangeReport {
            target: change.target.clone(),
            disposition,
        });
    }
    let candidate = validate_candidate(candidate)?;
    Ok(crate::integration::IntegratedProposal {
        id: proposal.id.clone(),
        reports,
        candidate,
    })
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

/// Applies one change to the candidate, or fails the whole proposal.
fn apply_change(
    candidate: &mut Value,
    change: &crate::integration::ProposedChange,
) -> Result<ChangeDisposition, IntegrationError> {
    let mut segments = change.target.entity.segments();
    segments.extend(change.target.pointer.segments());
    let target = change.target.address();
    let current = document::get_at(candidate, &segments).cloned();
    let expected = match &change.expected {
        ExpectedState::Absent => current.is_none(),
        ExpectedState::Present { digest } => match &current {
            Some(value) => canonical_digest(value)? == *digest,
            None => false,
        },
    };
    if !expected {
        return Err(IntegrationError::StalePrecondition {
            target,
            expected: format!("{:?}", change.expected),
            actual: current
                .as_ref()
                .map_or_else(|| "absent".to_owned(), ToString::to_string),
            accepted: Vec::new(),
        });
    }
    match &change.mutation {
        Mutation::Set { payload } => {
            if current.as_ref() == Some(payload.as_value()) {
                return Ok(ChangeDisposition::AlreadyApplied);
            }
            document::set_at(candidate, &segments, payload.as_value().clone()).map_err(
                |error| IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: error.to_string(),
                },
            )?;
            Ok(ChangeDisposition::Applied)
        }
        Mutation::Remove => document::remove_at(candidate, &segments)
            .map(|_| ChangeDisposition::Applied)
            .map_err(|error| IntegrationError::Rejected {
                target: change.target.address(),
                reason: error.to_string(),
            }),
        Mutation::AttachEvidence {
            evidence,
            alternative,
        } => {
            let Some(value) = current else {
                return Err(IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: "there is no claim to attach evidence to".to_owned(),
                });
            };
            let consolidated =
                crate::integration::evidence::attach(&value, evidence, alternative.as_deref())?;
            if consolidated == value {
                return Ok(ChangeDisposition::AlreadyApplied);
            }
            document::set_at(candidate, &segments, consolidated).map_err(|error| {
                IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: error.to_string(),
                }
            })?;
            Ok(ChangeDisposition::EvidenceConsolidated)
        }
        Mutation::Dispute { payload, evidence } => {
            let Some(value) = current else {
                return Err(IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: "a dispute needs an existing claim to contradict".to_owned(),
                });
            };
            let disputed =
                crate::integration::evidence::dispute(&value, payload.as_value(), evidence)?;
            document::set_at(candidate, &segments, disputed).map_err(|error| {
                IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: error.to_string(),
                }
            })?;
            Ok(ChangeDisposition::ConflictRecorded)
        }
        Mutation::ResolveDispute {
            alternative,
            evidence,
        } => {
            let Some(value) = current else {
                return Err(IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: "there is no dispute to resolve".to_owned(),
                });
            };
            let resolved = crate::integration::evidence::resolve(&value, alternative, evidence)?;
            document::set_at(candidate, &segments, resolved).map_err(|error| {
                IntegrationError::Rejected {
                    target: change.target.address(),
                    reason: error.to_string(),
                }
            })?;
            Ok(ChangeDisposition::Applied)
        }
    }
}

/// Parses and re-validates the candidate document.
fn validate_candidate(candidate: Value) -> Result<Registry, IntegrationError> {
    let registry: Registry = serde_json::from_value(candidate).map_err(|error| {
        IntegrationError::InvalidCandidate(crate::registry::RegistryError::Malformed {
            path: std::path::PathBuf::from("<candidate>"),
            source: error,
        })
    })?;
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
