//! What a resolution asks for and the values it reports.

use norte_types::InferenceOperation;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{OfferingId, SurfaceId},
    knowledge::{Applicability, Knowledge},
};

/// What to resolve, under which conditions, at which evaluation time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolutionRequest {
    /// The offering.
    pub offering: OfferingId,
    /// The API surface.
    pub surface: SurfaceId,
    /// The operation.
    pub operation: InferenceOperation,
    /// Conditions the answer must apply under.
    #[serde(default)]
    pub conditions: Applicability,
    /// The evaluation time; resolution never reads the clock itself.
    pub as_of: jiff::Timestamp,
}

/// One resolved property with the evidence that supports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PropertyProvenance {
    /// The property's canonical address within the contract.
    pub property: String,
    /// What is known about it, as canonical JSON.
    #[serde(flatten)]
    pub knowledge: Knowledge<CanonicalValue>,
    /// The value the records declare structurally, when it is not a knowledge
    /// claim. It carries no evidence because none supports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared: Option<serde_json::Value>,
}

impl<'de> Deserialize<'de> for PropertyProvenance {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document {
            property: String,
            #[serde(flatten)]
            knowledge: Knowledge<CanonicalValue>,
            #[serde(default)]
            declared: Option<serde_json::Value>,
        }

        let document = Document::deserialize(deserializer)?;
        Ok(Self {
            property: document.property,
            knowledge: document.knowledge,
            declared: document.declared,
        })
    }
}

/// A JSON value ordered by its canonical text.
///
/// `serde_json::Value` has no `Ord`, but knowledge consolidation needs one:
/// ordering by canonical serialization is deterministic and keeps
/// `Knowledge<CanonicalValue>` usable with the same invariants as any value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct CanonicalValue(serde_json::Value);

impl CanonicalValue {
    /// Wraps a JSON value.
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

impl PartialOrd for CanonicalValue {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CanonicalValue {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.to_string().cmp(&other.0.to_string())
    }
}
