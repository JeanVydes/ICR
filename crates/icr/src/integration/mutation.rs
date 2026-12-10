//! What a change asks to do.
//!
//! A knowledge target accepts only the semantic operations; a structural
//! target accepts `Set` and `Remove`. The authority, not the caller, decides
//! which applies to a given address.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    evidence::EvidenceRefs,
    integration::{KnowledgeOperation, ProposalPayload},
};

/// A requested change to one property.
///
/// A knowledge target accepts only the semantic operations: there is no
/// generic `Set` or `Remove` that could replace disputed knowledge, discard an
/// alternative's evidence, or edit a knowledge document's internals. A
/// structural target accepts `Set` and `Remove`; replacing an ancestor of
/// knowledge is checked against every knowledge document below it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mutation", rename_all = "snake_case")]
pub enum Mutation {
    /// Add or replace a structural value, validated for the target.
    Set {
        /// The replacement, validated for the target.
        payload: ProposalPayload,
    },
    /// Remove a structural property, when its domain permits removal.
    Remove,
    /// Establish knowledge that is unknown, or reaffirm it with more evidence.
    Establish {
        /// The value.
        payload: ProposalPayload,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Record a contradictory value, keeping every existing alternative and
    /// its evidence.
    Dispute {
        /// The contradictory value.
        payload: ProposalPayload,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Add evidence to a claim, or to one named alternative of a dispute.
    AttachEvidence {
        /// The additional evidence.
        evidence: EvidenceRefs,
        /// The alternative, by canonical value text, when the target is
        /// disputed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alternative: Option<String>,
    },
    /// End a dispute by selecting one existing alternative, explicitly.
    ResolveDispute {
        /// The canonical value text of the selected alternative.
        alternative: String,
        /// Evidence for the decision.
        evidence: EvidenceRefs,
    },
    /// Replace knowledge with a newer value, explicitly.
    Supersede {
        /// The new value.
        payload: ProposalPayload,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Correct an established value, explicitly.
    Correct {
        /// The corrected value.
        payload: ProposalPayload,
        /// Its evidence.
        evidence: EvidenceRefs,
    },
    /// Withdraw knowledge, explicitly leaving it unknown.
    Withdraw {
        /// Evidence for the withdrawal.
        evidence: EvidenceRefs,
    },
}

impl Mutation {
    /// The semantic knowledge operation this mutation requests, if any.
    #[must_use]
    pub fn knowledge_operation(&self) -> Option<KnowledgeOperation> {
        match self {
            Self::Set { .. } | Self::Remove => None,
            Self::Establish { payload, evidence } => Some(KnowledgeOperation::Establish {
                value: payload.as_value().clone(),
                evidence: evidence.clone(),
            }),
            Self::Dispute { payload, evidence } => Some(KnowledgeOperation::Dispute {
                value: payload.as_value().clone(),
                evidence: evidence.clone(),
            }),
            Self::AttachEvidence {
                evidence,
                alternative,
            } => Some(KnowledgeOperation::AttachEvidence {
                evidence: evidence.clone(),
                alternative: alternative.clone(),
            }),
            Self::ResolveDispute {
                alternative,
                evidence,
            } => Some(KnowledgeOperation::Resolve {
                alternative: alternative.clone(),
                evidence: evidence.clone(),
            }),
            Self::Supersede { payload, evidence } => Some(KnowledgeOperation::Supersede {
                value: payload.as_value().clone(),
                evidence: evidence.clone(),
            }),
            Self::Correct { payload, evidence } => Some(KnowledgeOperation::Correct {
                value: payload.as_value().clone(),
                evidence: evidence.clone(),
            }),
            Self::Withdraw { evidence } => Some(KnowledgeOperation::Withdraw {
                evidence: evidence.clone(),
            }),
        }
    }

    /// Whether this mutation is a semantic knowledge operation.
    #[must_use]
    pub const fn is_knowledge_operation(&self) -> bool {
        !matches!(self, Self::Set { .. } | Self::Remove)
    }
}
