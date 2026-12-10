//! Evidence-backed claims and the Registry's knowledge states.
//!
//! A [`Claim`] is one candidate value with the evidence that supports it. A
//! [`Knowledge`] is either unknown, one established claim, or a [`DisputedClaim`]
//! holding incompatible alternatives. The invariants are enforced by the
//! constructors *and* by deserialization, so a value read from JSON is as valid
//! as one built in Rust:
//!
//! - an established claim always carries non-empty evidence, which
//!   [`crate::evidence::EvidenceRefs`] itself guarantees;
//! - a dispute holds at least two distinct values, and identical values are
//!   consolidated into one alternative whose evidence is the union;
//! - alternatives are ordered, so the representation does not depend on the
//!   order in which researchers submitted them.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::evidence::EvidenceRefs;
use crate::knowledge::KnowledgeError;

/// One candidate value and the evidence supporting it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct Claim<T> {
    /// The candidate value.
    value: T,
    /// The evidence that supports it.
    evidence: EvidenceRefs,
}

impl<T> Claim<T> {
    /// A claim of `value`, supported by `evidence`.
    #[must_use]
    pub fn new(value: T, evidence: EvidenceRefs) -> Self {
        Self { value, evidence }
    }

    /// The claimed value.
    #[must_use]
    pub fn value(&self) -> &T {
        &self.value
    }

    /// The supporting evidence.
    #[must_use]
    pub fn evidence(&self) -> &EvidenceRefs {
        &self.evidence
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Claim<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ClaimDocument<T> {
            value: T,
            evidence: EvidenceRefs,
        }

        let document = ClaimDocument::deserialize(deserializer)?;
        Ok(Self::new(document.value, document.evidence))
    }
}

/// Incompatible candidate values under the same applicability.
///
/// Deserialization and construction consolidate alternatives that hold an
/// equal value, merging their evidence, and reject a set with fewer than two
/// distinct values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct DisputedClaim<T> {
    /// The incompatible alternatives, ordered by value.
    #[schemars(length(min = 2))]
    alternatives: Vec<Claim<T>>,
}

impl<T: PartialEq + Ord> DisputedClaim<T> {
    /// A dispute over `alternatives`.
    ///
    /// Identical values are consolidated, and the result is ordered, so the
    /// same alternatives always produce the same dispute.
    ///
    /// # Errors
    ///
    /// Returns [`KnowledgeError::InsufficientAlternatives`] when fewer than two
    /// distinct values remain.
    pub fn new(alternatives: impl IntoIterator<Item = Claim<T>>) -> Result<Self, KnowledgeError> {
        let mut consolidated: Vec<Claim<T>> = Vec::new();
        for claim in alternatives {
            if let Some(existing) = consolidated
                .iter_mut()
                .find(|existing| existing.value == claim.value)
            {
                existing.evidence.extend(&claim.evidence);
            } else {
                consolidated.push(claim);
            }
        }
        consolidated.sort();
        if consolidated.len() < 2 {
            return Err(KnowledgeError::InsufficientAlternatives);
        }
        Ok(Self {
            alternatives: consolidated,
        })
    }

    /// The incompatible alternatives, ordered by value.
    #[must_use]
    pub fn alternatives(&self) -> &[Claim<T>] {
        &self.alternatives
    }
}

impl<T> DisputedClaim<T> {
    /// The alternatives, without requiring any comparison bound.
    #[must_use]
    pub fn entries(&self) -> &[Claim<T>] {
        &self.alternatives
    }
}

impl<'de, T: Deserialize<'de> + Ord> Deserialize<'de> for DisputedClaim<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct DisputedDocument<T> {
            alternatives: Vec<Claim<T>>,
        }

        let document = DisputedDocument::deserialize(deserializer)?;
        Self::new(document.alternatives).map_err(de::Error::custom)
    }
}
