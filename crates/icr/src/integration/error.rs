//! The typed outcomes of proposal integration.

use thiserror::Error;

use crate::{
    canonical::CanonicalError,
    integration::{PropertyRef, ProposalId},
    registry::RegistryError,
};

/// What happened to one proposed change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeDisposition {
    /// The change was applied to the candidate.
    Applied,
    /// The candidate already held the requested value.
    AlreadyApplied,
    /// The value matched, so only the additional evidence was merged.
    EvidenceConsolidated,
    /// Unknown knowledge became established.
    Established,
    /// A contradictory value was recorded alongside the existing ones.
    ConflictRecorded,
    /// A dispute was ended by selecting an existing alternative.
    DisputeResolved,
    /// Established or disputed knowledge was replaced by a newer value.
    Superseded,
    /// An established value was corrected.
    Corrected,
    /// Knowledge was withdrawn, leaving it unknown.
    Withdrawn,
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

/// The integrated result: the reports and the validated candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegratedProposal {
    /// The proposal identity.
    pub id: ProposalId,
    /// Whether the proposal's base was the current revision. A proposal with
    /// an older but known base is rebased, and its per-property preconditions
    /// decide whether each change still applies.
    pub base_matched: bool,
    /// One report per change, in the proposal's order.
    pub reports: Vec<ChangeReport>,
    /// The validated candidate Registry.
    pub candidate: crate::Registry,
    /// The candidate's identity: the revision it was integrated against and
    /// the canonical digest of its content.
    pub identity: crate::identity::CandidateId,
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
    /// The proposal carries more changes than one integration accepts.
    #[error("the proposal has {changes} changes, more than the limit of {limit}")]
    TooManyChanges {
        /// Its change count.
        changes: usize,
        /// The accepted bound.
        limit: usize,
    },
    /// Two changes target the same or overlapping properties.
    #[error("the proposal targets overlapping properties ({kind}): {first} and {second}")]
    OverlappingTargets {
        /// The first target.
        first: String,
        /// The second target.
        second: String,
        /// How they overlap.
        kind: &'static str,
    },
    /// The base is neither current nor a known earlier revision.
    #[error("the proposal's base {base} is unknown (current: {current})")]
    UnknownBase {
        /// The declared base.
        base: String,
        /// The current revision.
        current: String,
    },
    /// The identity was already integrated.
    #[error("proposal {id} was already integrated")]
    AlreadyIntegrated {
        /// The proposal.
        id: ProposalId,
    },
    /// The identity was reused for different content.
    #[error("proposal {id} was already admitted with different content ({admitted} vs {received})")]
    ProposalIdentityReused {
        /// The reused identity.
        id: ProposalId,
        /// The digest admitted first.
        admitted: String,
        /// The digest received now.
        received: String,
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
    /// A mutation is not authorized for its target.
    #[error("{mutation} is not authorized for {target}")]
    UnauthorizedMutation {
        /// The target.
        target: String,
        /// The requested mutation.
        mutation: String,
    },
    /// A mutation would change captured evidence in place.
    ///
    /// Evidence identities bind immutable content: a corrected source
    /// revision or observation is a new record, superseding the old one.
    #[error("{mutation} cannot change the captured evidence {target}: supersede it instead")]
    ImmutableEvidence {
        /// The evidence record.
        target: String,
        /// The requested mutation.
        mutation: String,
    },
    /// A mutation was rejected by its semantic operation.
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
    /// The candidate could not be decoded.
    #[error("decoding the candidate: {0}")]
    Decode(serde_json::Error),
    /// A value could not be encoded.
    #[error("encoding a value: {0}")]
    Encode(serde_json::Error),
    /// A value has no canonical representation.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
}
