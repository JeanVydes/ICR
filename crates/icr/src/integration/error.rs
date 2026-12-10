//! The typed outcomes of proposal integration.

use thiserror::Error;

use crate::{
    canonical::CanonicalError,
    integration::{PropertyRef, ProposalId},
    registry::RegistryError,
};

/// What happened to one proposed change.
///
/// The variants that report a problem also carry the change they refer to, so a
/// caller never has to match a bare status against an external list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeDisposition {
    /// The change was applied to the candidate.
    Applied,
    /// The candidate already held the requested value.
    AlreadyApplied,
    /// The value matched, so only the additional evidence was merged.
    EvidenceConsolidated,
    /// The value conflicted with current knowledge, so a dispute was recorded.
    ConflictRecorded,
    /// The proposer's expected state no longer matches its base.
    StalePrecondition {
        /// What was expected.
        expected: String,
        /// What the base actually holds.
        actual: String,
    },
    /// The change was rejected; the whole proposal is not applied.
    Rejected {
        /// Why.
        reason: String,
    },
}

/// One change and its disposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeReport {
    /// The change's target.
    pub target: PropertyRef,
    /// What happened.
    pub disposition: ChangeDisposition,
}

impl ChangeReport {
    /// Whether this change's disposition is a successful integration.
    #[must_use]
    pub fn is_accepted(&self) -> bool {
        matches!(
            self.disposition,
            ChangeDisposition::Applied
                | ChangeDisposition::AlreadyApplied
                | ChangeDisposition::EvidenceConsolidated
                | ChangeDisposition::ConflictRecorded
        )
    }
}

/// The integrated result: the reports and the validated candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegratedProposal {
    /// The proposal identity.
    pub id: ProposalId,
    /// One report per change, in the proposal's order.
    pub reports: Vec<ChangeReport>,
    /// The validated candidate Registry.
    pub candidate: crate::Registry,
}

/// Why a proposal could not be integrated.
#[derive(Debug, Error)]
pub enum IntegrationError {
    /// The proposal format version is not supported.
    #[error("unsupported proposal schema version: {version}")]
    UnsupportedSchemaVersion {
        /// The declared version.
        version: String,
    },
    /// The proposal changes nothing.
    #[error("the proposal has no changes")]
    Empty,
    /// Two changes target the same property.
    #[error("the proposal targets {target} more than once")]
    DuplicateTarget {
        /// The repeated target.
        target: String,
    },
    /// The proposal's base revision is not the one supplied.
    #[error("the proposal's base {base} is not the supplied base")]
    BaseMismatch {
        /// The declared base.
        base: String,
    },
    /// The proposal has already been integrated.
    #[error("proposal {id} was already integrated")]
    AlreadyIntegrated {
        /// The proposal.
        id: ProposalId,
    },
    /// A precondition failed, so nothing was applied.
    ///
    /// `accepted` lists what the proposal would have changed before the
    /// failure, for diagnosis; none of it was applied.
    #[error("stale proposal: {target} expected {expected}, found {actual}")]
    StalePrecondition {
        /// The target.
        target: String,
        /// What was expected.
        expected: String,
        /// What was found.
        actual: String,
        /// Changes that would have been accepted before this failure.
        accepted: Vec<ChangeReport>,
    },
    /// A change could not be applied.
    #[error("change on {target} was rejected: {reason}")]
    Rejected {
        /// The target.
        target: String,
        /// Why.
        reason: String,
    },
    /// The resulting candidate is not a valid Registry.
    #[error("the candidate is invalid: {0}")]
    InvalidCandidate(RegistryError),
    /// A value has no canonical representation.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
}
