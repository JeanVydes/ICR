//! The knowledge states of one property.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::{Claim, DisputedClaim};
use crate::evidence::EvidenceRefs;
use crate::knowledge::KnowledgeError;

/// The Registry's knowledge of one property.
///
/// Unknown is not the same as unsupported: an absent answer is preserved as
/// [`Knowledge::Unknown`] rather than collapsed into a negative one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Knowledge<T> {
    /// No established value.
    Unknown,
    /// A value supported by accepted evidence.
    Established(Claim<T>),
    /// Multiple incompatible values remain unresolved.
    Disputed(DisputedClaim<T>),
}

impl<T> Knowledge<T> {
    /// Unknown knowledge.
    #[must_use]
    pub const fn unknown() -> Self {
        Self::Unknown
    }

    /// The established claim, when there is one.
    #[must_use]
    pub const fn as_established(&self) -> Option<&Claim<T>> {
        match self {
            Self::Established(claim) => Some(claim),
            Self::Unknown | Self::Disputed(_) => None,
        }
    }

    /// The dispute, when there is one.
    #[must_use]
    pub const fn as_disputed(&self) -> Option<&DisputedClaim<T>> {
        match self {
            Self::Disputed(dispute) => Some(dispute),
            Self::Unknown | Self::Established(_) => None,
        }
    }
}

impl<T: PartialEq + Ord> Knowledge<T> {
    /// A dispute over `alternatives`.
    ///
    /// # Errors
    ///
    /// Returns [`KnowledgeError::InsufficientAlternatives`] when fewer than two
    /// distinct values remain after consolidation.
    pub fn disputed(
        alternatives: impl IntoIterator<Item = Claim<T>>,
    ) -> Result<Self, KnowledgeError> {
        DisputedClaim::new(alternatives).map(Self::Disputed)
    }
}

/// The borrowed wire form of [`Knowledge`], used for serialization.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum KnowledgeRef<'a, T> {
    Unknown,
    Established {
        value: &'a T,
        evidence: &'a EvidenceRefs,
    },
    Disputed {
        alternatives: &'a [Claim<T>],
    },
}

/// The owned wire form of [`Knowledge`], used for deserialization.
#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum KnowledgeDocument<T> {
    Unknown(UnknownState),
    Established(EstablishedState<T>),
    Disputed(DisputedState<T>),
}

/// A known state that carries nothing, and accepts nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnknownState {}

/// The established state's fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EstablishedState<T> {
    value: T,
    evidence: EvidenceRefs,
}

/// The disputed state's fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DisputedState<T> {
    alternatives: Vec<Claim<T>>,
}

impl<T: Serialize> Serialize for Knowledge<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::Unknown => KnowledgeRef::Unknown,
            Self::Established(claim) => KnowledgeRef::Established {
                value: claim.value(),
                evidence: claim.evidence(),
            },
            Self::Disputed(dispute) => KnowledgeRef::Disputed {
                alternatives: dispute.entries(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de, T: Deserialize<'de> + Ord> Deserialize<'de> for Knowledge<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match KnowledgeDocument::deserialize(deserializer)? {
            KnowledgeDocument::Unknown(_) => Ok(Self::Unknown),
            KnowledgeDocument::Established(document) => Ok(Self::Established(Claim::new(
                document.value,
                document.evidence,
            ))),
            KnowledgeDocument::Disputed(document) => DisputedClaim::new(document.alternatives)
                .map(Self::Disputed)
                .map_err(de::Error::custom),
        }
    }
}

impl<T: JsonSchema> JsonSchema for Knowledge<T> {
    fn schema_name() -> Cow<'static, str> {
        Cow::Owned(format!("Knowledge_for_{}", T::schema_name()))
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Owned(format!("{}::Knowledge<{}>", module_path!(), T::schema_id()))
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let value = generator.subschema_for::<T>();
        let evidence = generator.subschema_for::<EvidenceRefs>();
        let claim = generator.subschema_for::<Claim<T>>();
        schemars::json_schema!({
            "oneOf": [
                {
                    "type": "object",
                    "properties": { "state": { "const": "unknown" } },
                    "required": ["state"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": {
                        "state": { "const": "established" },
                        "value": value,
                        "evidence": evidence
                    },
                    "required": ["state", "value", "evidence"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": {
                        "state": { "const": "disputed" },
                        "alternatives": {
                            "type": "array",
                            "minItems": 2,
                            "items": claim
                        }
                    },
                    "required": ["state", "alternatives"],
                    "additionalProperties": false
                }
            ]
        })
    }
}
