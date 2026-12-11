//! The guards a proposal passes before its candidate is accepted.
//!
//! Shape, preconditions and re-validation are separate from the authority
//! dispatch in `apply`: an unauthorized mutation is refused there, while these
//! functions decide whether an authorized one is still applicable and whether
//! its result is a valid Registry.

use serde_json::Value;

use crate::{
    canonical::canonical_digest,
    integration::{ExpectedState, IntegrationError, PROPOSAL_SCHEMA_VERSION, Proposal},
    registry::Registry,
};

/// The structural rules every proposal must satisfy.
pub(super) fn validate_shape(proposal: &Proposal) -> Result<(), IntegrationError> {
    if proposal.schema_version != PROPOSAL_SCHEMA_VERSION {
        return Err(IntegrationError::UnsupportedSchemaVersion {
            version: proposal.schema_version.clone(),
        });
    }
    if proposal.changes.is_empty() {
        return Err(IntegrationError::Empty);
    }
    if proposal.changes.len() > crate::integration::MAX_CHANGES {
        return Err(IntegrationError::TooManyChanges {
            changes: proposal.changes.len(),
            limit: crate::integration::MAX_CHANGES,
        });
    }
    // Overlap, not just equality: a parent and its child, or two encodings of
    // one address, would make the result depend on application order.
    if let Some(overlap) = crate::integration::overlaps(&proposal.changes)
        .into_iter()
        .next()
    {
        return Err(IntegrationError::OverlappingTargets {
            first: overlap.first,
            second: overlap.second,
            kind: overlap.kind.as_str(),
        });
    }
    Ok(())
}

/// Checks the proposer's expected state against the value in the candidate.
pub(super) fn check_precondition(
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
pub(super) fn validate_candidate(candidate: Value) -> Result<Registry, IntegrationError> {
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
