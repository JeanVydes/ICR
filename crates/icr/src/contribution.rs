//! The lifecycle of a contribution.
//!
//! A contribution moves through explicit states, each with the facts that make
//! it meaningful: a review exists only for a constructed candidate, an
//! integration only for an accepted one, a publication only for an integrated
//! revision. Representing them as one enum rather than independent booleans
//! makes an incoherent combination (integrated but never reviewed, published
//! but not integrated) unrepresentable.
//!
//! Git remains the authoritative history of accepted knowledge. These states
//! are operational: they say where a contribution is in the pipeline, not what
//! the Registry knows.

pub mod github;
pub mod github_pr;
pub mod github_review_webhook;
pub mod github_server;
pub mod github_webhook;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{CandidateId, RevisionId},
    integration::ProposalId,
    review::{ReviewOutcome, ReviewReport},
};

/// Where a contribution stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ContributionState {
    /// Received, not yet validated.
    Submitted {
        /// The proposal identity.
        proposal: ProposalId,
    },
    /// Validated against its base; a candidate could be constructed.
    Validated {
        /// The proposal identity.
        proposal: ProposalId,
        /// The identity of the constructed candidate.
        candidate: CandidateId,
    },
    /// A candidate exists and is awaiting independent review.
    UnderReview {
        /// The proposal identity.
        proposal: ProposalId,
        /// The identity of the candidate under review.
        candidate: CandidateId,
    },
    /// Reviewed, with the recorded outcome.
    Reviewed {
        /// The proposal identity.
        proposal: ProposalId,
        /// The identity of the reviewed candidate.
        candidate: CandidateId,
        /// The review's conclusion.
        outcome: ReviewOutcome,
    },
    /// Accepted for integration: the review accepted exactly this candidate.
    Approved {
        /// The proposal identity.
        proposal: ProposalId,
        /// The approved candidate identity.
        candidate: CandidateId,
        /// The report that accepted it.
        review: Box<ReviewReport>,
    },
    /// The contribution was rejected.
    Rejected {
        /// The proposal identity.
        proposal: ProposalId,
        /// Why.
        reason: String,
    },
    /// The changes conflict and cannot be integrated together.
    Conflicted {
        /// The proposal identity.
        proposal: ProposalId,
        /// The conflicting targets.
        targets: Vec<String>,
    },
    /// Integrated into a Git revision.
    Integrated {
        /// The proposal identity.
        proposal: ProposalId,
        /// The integrated candidate.
        candidate: CandidateId,
        /// The Git revision holding it.
        revision: RevisionId,
    },
    /// Published as a snapshot generation.
    Published {
        /// The proposal identity.
        proposal: ProposalId,
        /// The Git revision published.
        revision: RevisionId,
        /// The generation identity.
        generation: String,
    },
    /// Withdrawn by its contributor or superseded by another contribution.
    Superseded {
        /// The proposal identity.
        proposal: ProposalId,
        /// Why.
        reason: String,
    },
}

impl ContributionState {
    /// The proposal this state belongs to.
    #[must_use]
    pub const fn proposal(&self) -> &ProposalId {
        match self {
            Self::Submitted { proposal }
            | Self::Validated { proposal, .. }
            | Self::UnderReview { proposal, .. }
            | Self::Reviewed { proposal, .. }
            | Self::Approved { proposal, .. }
            | Self::Rejected { proposal, .. }
            | Self::Conflicted { proposal, .. }
            | Self::Integrated { proposal, .. }
            | Self::Published { proposal, .. }
            | Self::Superseded { proposal, .. } => proposal,
        }
    }

    /// Whether the state is terminal for this contribution.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Rejected { .. }
                | Self::Integrated { .. }
                | Self::Published { .. }
                | Self::Superseded { .. }
        )
    }

    /// Moves to integration, only from an approval of the same candidate.
    ///
    /// # Errors
    ///
    /// Returns [`LifecycleError::NotApproved`] when the state is not an
    /// approval of `candidate`, since integration without acceptance would
    /// bypass review.
    pub fn integrate(
        self,
        candidate: &CandidateId,
        revision: RevisionId,
    ) -> Result<Self, LifecycleError> {
        match self {
            Self::Approved {
                proposal,
                candidate: approved,
                review,
            } if &approved == candidate && review.accepts(candidate) => Ok(Self::Integrated {
                proposal,
                candidate: approved,
                revision,
            }),
            _ => Err(LifecycleError::NotApproved),
        }
    }

    /// Moves to publication, only from an integration of the same revision.
    ///
    /// # Errors
    ///
    /// Returns [`LifecycleError::NotIntegrated`] when the state is not an
    /// integration of `revision`.
    pub fn publish(
        self,
        revision: &RevisionId,
        generation: String,
    ) -> Result<Self, LifecycleError> {
        match self {
            Self::Integrated {
                proposal,
                revision: integrated,
                ..
            } if &integrated == revision => Ok(Self::Published {
                proposal,
                revision: integrated,
                generation,
            }),
            _ => Err(LifecycleError::NotIntegrated),
        }
    }
}

/// Why a lifecycle transition is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LifecycleError {
    /// The contribution was not approved for this candidate.
    #[error("the contribution is not approved for this candidate")]
    NotApproved,
    /// The contribution was not integrated at this revision.
    #[error("the contribution is not integrated at this revision")]
    NotIntegrated,
}
