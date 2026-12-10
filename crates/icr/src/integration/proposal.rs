//! Proposals: immutable candidate changes against an identified Registry
//! state.
//!
//! A proposal is not a filesystem patch, a replacement for Git, an arbitrary
//! JSON merge, a database mutation or a shell command. It names typed targets
//! in the authoritative Registry and asks for typed operations, each guarded by
//! a precondition. The integration module applies them atomically.

use std::{collections::BTreeMap, str::FromStr};

use norte_core::Digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    evidence::EvidenceRefs,
    identity::{InvalidIdentifier, RevisionId, validate_name},
    integration::PropertyRef,
    knowledge::Knowledge,
};

/// The schema version of the proposal format itself.
pub const PROPOSAL_SCHEMA_VERSION: &str = "1";

/// The identity of a proposal, unique within one integration history.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ProposalId(String);

impl ProposalId {
    /// A proposal identity from `value`.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidIdentifier`] when the value does not follow the
    /// Registry identifier grammar.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidIdentifier> {
        let value = value.into();
        validate_name(&value)?;
        Ok(Self(value))
    }

    /// The identity as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProposalId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for ProposalId {
    type Err = InvalidIdentifier;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

/// Who or what produced a proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProposalOrigin {
    /// A research run.
    Research {
        /// The agent that produced it.
        agent: String,
        /// The run's operational identity.
        run: String,
    },
    /// A human contributor.
    Human {
        /// The contributor's identity.
        contributor: String,
    },
}

/// What a mutation expects to find at its target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ExpectedState {
    /// The target did not exist in the base state.
    Absent,
    /// The target held this value, identified by its canonical digest.
    Present {
        /// The digest of the base value.
        #[schemars(with = "crate::schema::DigestJson")]
        digest: Digest,
    },
}

/// A bounded dynamic document at the proposal boundary.
///
/// It is parsed into the target's typed representation before use, never
/// applied as a raw JSON patch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct ProposalPayload(serde_json::Value);

impl ProposalPayload {
    /// A payload from a JSON value.
    #[must_use]
    pub fn new(value: serde_json::Value) -> Self {
        Self(value)
    }

    /// The wrapped value.
    #[must_use]
    pub const fn as_value(&self) -> &serde_json::Value {
        &self.0
    }
}

/// A requested change to one property.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mutation", rename_all = "snake_case")]
pub enum Mutation {
    /// Add or replace a schema-validated value.
    Set {
        /// The replacement, validated for the target.
        payload: ProposalPayload,
    },
    /// Remove a property, when its domain permits removal.
    Remove,
    /// Add evidence to the claim at the target.
    AttachEvidence {
        /// The additional evidence.
        evidence: EvidenceRefs,
        /// The alternative to attach it to, by its canonical value text.
        ///
        /// Required when the target is disputed and more than one
        /// alternative exists, so evidence is never attached to an arbitrary
        /// alternative.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alternative: Option<String>,
    },
    /// Record a newly discovered contradictory value without resubmitting the
    /// existing one.
    ///
    /// The integration authority reads the existing value at the target and
    /// keeps it, with its evidence, as one alternative of the dispute; the
    /// proposing value, with the proposer's evidence, becomes the other.
    /// Nothing is discarded and no winner is chosen.
    Dispute {
        /// The contradictory value.
        payload: ProposalPayload,
        /// The evidence supporting it.
        evidence: EvidenceRefs,
    },
    /// Resolve a dispute to one alternative, explicitly authorized.
    ///
    /// The selected alternative keeps its own value and evidence; the
    /// resolution itself is recorded as an explicit change, never as a silent
    /// selection.
    ResolveDispute {
        /// The canonical value text of the selected alternative.
        alternative: String,
        /// Evidence supporting the resolution decision.
        evidence: EvidenceRefs,
    },
}

/// One proposed mutation with its precondition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposedChange {
    /// The target property.
    pub target: PropertyRef,
    /// What the proposer observed at its base.
    pub expected: ExpectedState,
    /// What it asks to change.
    pub mutation: Mutation,
}

/// A proposed set of changes against one base revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    /// The proposal format version.
    pub schema_version: String,
    /// Its identity, used for idempotency.
    pub id: ProposalId,
    /// The Registry revision it was produced against.
    pub base: RevisionId,
    /// Where it came from.
    pub origin: ProposalOrigin,
    /// When it was produced, as recorded by its author.
    pub created_at: jiff::Timestamp,
    /// What it asks to change.
    pub changes: Vec<ProposedChange>,
}

impl Proposal {
    /// The attached evidence of every evidence-adding change.
    pub fn attached_evidence(&self) -> impl Iterator<Item = &EvidenceRefs> {
        self.changes
            .iter()
            .filter_map(|change| match &change.mutation {
                Mutation::AttachEvidence { evidence, .. } | Mutation::Dispute { evidence, .. } => {
                    Some(evidence)
                }
                Mutation::ResolveDispute { evidence, .. } => Some(evidence),
                Mutation::Set { .. } | Mutation::Remove => None,
            })
    }

    /// The canonical addresses this proposal targets, which must be distinct.
    #[must_use]
    pub fn targets(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for change in &self.changes {
            let count = counts.entry(change.target.address()).or_insert(0_usize);
            *count = count.saturating_add(1);
        }
        counts
    }
}

/// The candidate dataset, as addresses to canonical values.
///
/// It is a validated working state, not another authoritative Registry.
pub type CandidateState = BTreeMap<String, serde_json::Value>;

/// The knowledge held at one property, in its canonical JSON form.
pub type PropertyKnowledge = Knowledge<serde_json::Value>;
