//! Independent review of a candidate contribution.
//!
//! A review is not a boolean attached by the contributor: it is a separate
//! act by a separate actor, over an exact candidate, producing typed findings
//! and one outcome. Acceptance binds to the candidate's identity (its base and
//! digest), so a candidate changed after review is a different candidate and
//! the earlier acceptance no longer applies.
//!
//! What a review establishes is limited: it is a controlled decision
//! boundary, not a proof. Machine-checkable properties (evidence resolution,
//! graph validity, scope containment) are enforced by validation; the
//! reviewer's judgement covers what a validator cannot decide, such as whether
//! an observation actually supports an interpretation of a source.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{identity::CandidateId, knowledge::Knowledge};

/// What a review found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewFinding {
    /// The cited evidence does not actually support the claim.
    EvidenceIrrelevant {
        /// The property concerned.
        property: String,
        /// Why the evidence does not apply.
        reason: String,
    },
    /// The evidence is weak, indirect or of uncertain provenance.
    EvidenceQuality {
        /// The property concerned.
        property: String,
        /// The assessed quality.
        assessment: String,
    },
    /// A claim's scope exceeds what its evidence establishes.
    ScopeInconsistent {
        /// The property concerned.
        property: String,
        /// Why the scope does not follow.
        reason: String,
    },
    /// The contribution contradicts existing knowledge without addressing it.
    UnaddressedContradiction {
        /// The property concerned.
        property: String,
        /// The existing knowledge it conflicts with.
        existing: String,
    },
    /// A conclusion is asserted but not supported by the material supplied.
    UnsupportedConclusion {
        /// The asserted conclusion.
        conclusion: String,
    },
    /// The material is ambiguous and the reviewer cannot decide.
    Ambiguous {
        /// What is ambiguous.
        detail: String,
    },
    /// Verification is missing for a property that requires it.
    MissingVerification {
        /// The property concerned.
        property: String,
        /// What verification is needed.
        required: String,
    },
    /// A concrete correction the contributor can apply.
    ProposedCorrection {
        /// The property concerned.
        property: String,
        /// The correction.
        correction: String,
    },
}

impl ReviewFinding {
    /// Whether this finding blocks acceptance until it is resolved.
    ///
    /// An ambiguity is informational: it is resolved by `Inconclusive`, not by
    /// acceptance. Every other finding names something to fix or justify.
    #[must_use]
    pub const fn is_blocking(&self) -> bool {
        !matches!(self, Self::Ambiguous { .. })
    }

    /// The property or subject this finding is about.
    #[must_use]
    pub fn subject(&self) -> &str {
        match self {
            Self::EvidenceIrrelevant { property, .. }
            | Self::EvidenceQuality { property, .. }
            | Self::ScopeInconsistent { property, .. }
            | Self::UnaddressedContradiction { property, .. }
            | Self::MissingVerification { property, .. }
            | Self::ProposedCorrection { property, .. } => property,
            Self::UnsupportedConclusion { conclusion } => conclusion,
            Self::Ambiguous { detail } => detail,
        }
    }
}

/// Who performed the review, and with what.
///
/// The reviewer is never the researcher: identity is recorded so the separation
/// is auditable, and a model-backed reviewer records its profile rather than an
/// unverifiable claim of independence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewerIdentity {
    /// The reviewer or reviewing service.
    pub reviewer: String,
    /// The model or profile used, when the review was model-assisted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// How a review concluded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ReviewOutcome {
    /// The candidate may proceed.
    Accepted {
        /// Why.
        reason: String,
    },
    /// The candidate needs changes.
    ChangesRequested {
        /// Why.
        reason: String,
    },
    /// The reviewer could not decide with the material available.
    Inconclusive {
        /// Why.
        reason: String,
    },
}

/// One completed review of one candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewReport {
    /// The exact candidate reviewed.
    pub candidate: CandidateId,
    /// Who reviewed it.
    pub reviewer: ReviewerIdentity,
    /// What was found, in a deterministic order.
    pub findings: Vec<ReviewFinding>,
    /// How it concluded.
    pub outcome: ReviewOutcome,
}

/// Why a review report is not admissible.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReviewError {
    /// An accepted review still holds unresolved blocking findings.
    #[error("an accepted review cannot hold blocking findings: {0}")]
    BlockingFindings(&'static str),
}

impl ReviewReport {
    /// The blocking findings, which acceptance cannot override.
    #[must_use]
    pub fn blocking_findings(&self) -> Vec<&ReviewFinding> {
        self.findings
            .iter()
            .filter(|finding| finding.is_blocking())
            .collect()
    }

    /// Checks the report against the candidate it claims to review.
    ///
    /// # Errors
    ///
    /// Returns [`ReviewError::BlockingFindings`] when the outcome is
    /// `Accepted` while a blocking finding remains.
    pub fn check(&self, candidate: &CandidateId) -> Result<(), ReviewError> {
        if self.candidate != *candidate {
            return Err(ReviewError::BlockingFindings(
                "the review is of another candidate",
            ));
        }
        if matches!(self.outcome, ReviewOutcome::Accepted { .. })
            && self.findings.iter().any(ReviewFinding::is_blocking)
        {
            return Err(ReviewError::BlockingFindings(
                "the review accepted a candidate it flagged",
            ));
        }
        Ok(())
    }

    /// Whether this report authorizes `candidate`.
    ///
    /// An acceptance is only valid for the exact candidate it reviewed.
    #[must_use]
    pub fn accepts(&self, candidate: &CandidateId) -> bool {
        self.candidate == *candidate
            && matches!(self.outcome, ReviewOutcome::Accepted { .. })
            && !self.findings.iter().any(ReviewFinding::is_blocking)
    }
}

/// The knowledge a review can report on, kept for API compatibility.
pub type ReviewedKnowledge<T> = Knowledge<T>;
