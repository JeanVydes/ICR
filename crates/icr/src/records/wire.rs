//! Wire descriptions: what a protocol family offers, descriptively.
//!
//! A wire contract describes; it never executes. Operations reuse Norte's
//! [`InferenceOperation`], [`OperationTransport`] and [`ExecutionMode`], and
//! quirks reuse [`Quirk`]/[`Quirks`]. Nothing here duplicates that vocabulary.

use std::collections::BTreeMap;

use norte::WireFamily;
use norte::{ExecutionMode, InferenceOperation, OperationTransport};
use norte_types::Quirk;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{SchemaId, SurfaceId},
    knowledge::{Applicability, Claim, Knowledge},
};

/// A descriptive wire contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WireContract {
    /// The wire family it describes.
    pub family: WireFamily,
    /// The operations it defines.
    pub operations: Vec<OperationDescription>,
}

/// One operation of a wire, with its transport, execution modes and schemas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OperationDescription {
    /// The operation, reusing Norte's vocabulary.
    pub operation: InferenceOperation,
    /// How it is transported.
    pub transport: Knowledge<OperationTransport>,
    /// The execution modes it supports.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub execution: Vec<Knowledge<ExecutionMode>>,
    /// Individually evidenced facts for this operation, keyed by stable local names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub facts: BTreeMap<String, Knowledge<super::OperationFact>>,
    /// The native request schema, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_schema: Option<SchemaId>,
    /// The native response schema, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_schema: Option<SchemaId>,
}

/// A quirk attributed to a provider or surface, with provenance and scope.
///
/// The quirk itself is Norte's; this adds where and when it was asserted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuirkAssertion {
    /// The surface the deviation was asserted for.
    pub surface: SurfaceId,
    /// The operation it affects, when it is operation-specific.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<InferenceOperation>,
    /// The conditions it applies under.
    pub scope: Applicability,
    /// The asserted deviation and its evidence.
    pub deviation: Claim<Quirk>,
}

/// The asserted quirks of a surface.
///
/// Two assertions of one quirk category with incompatible payloads are only
/// rejected when their scopes are identical; overlapping scopes are kept as
/// disputed knowledge (see [`crate::records::QuirkKnowledge::structural_inconsistency`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuirkKnowledge {
    /// The asserted deviations, keyed by their scope description.
    #[serde(default)]
    pub assertions: Vec<QuirkAssertion>,
}

/// Why a set of quirk assertions cannot become an effective [`Quirks`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QuirkConflict {
    /// The same quirk category was asserted with incompatible payloads.
    #[error("incompatible assertions of the same quirk category: {first:?} and {second:?}")]
    Incompatible {
        /// One asserted payload.
        first: Box<Quirk>,
        /// The other.
        second: Box<Quirk>,
    },
}

/// A descriptive contract's extension at an open boundary.
#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtensionDocument {
    /// The trusted schema the payload is validated against.
    pub schema: SchemaId,
    /// The bounded payload.
    #[schemars(with = "serde_json::Value")]
    pub payload: Box<serde_json::value::RawValue>,
}

impl PartialEq for ExtensionDocument {
    fn eq(&self, other: &Self) -> bool {
        self.schema == other.schema && self.payload.get() == other.payload.get()
    }
}

impl Eq for ExtensionDocument {}

/// A map of open extension values, keyed by extension name.
pub type Extensions = BTreeMap<String, ExtensionDocument>;

impl<'de> Deserialize<'de> for ExtensionDocument {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document {
            schema: SchemaId,
            payload: Box<serde_json::value::RawValue>,
        }

        let document = Document::deserialize(deserializer)?;
        Ok(Self {
            schema: document.schema,
            payload: document.payload,
        })
    }
}
