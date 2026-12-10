//! Entity references and property addresses.
//!
//! A typed target is one known entity category with its identity as payload,
//! plus a JSON Pointer into it: never an ambiguous string prefix.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::identity::{
    ContractId, ModelKey, ObservationId, OfferingId, SourceId, SourceRevisionId, SurfaceId,
};

/// The category of an entity a property belongs to.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum EntityRef {
    /// A provider record.
    Provider(#[schemars(with = "crate::schema::ProviderIdJson")] norte_core::ProviderId),
    /// A global model record.
    Model(ModelKey),
    /// An offering.
    Offering(OfferingId),
    /// An API surface.
    Surface(SurfaceId),
    /// A descriptive contract.
    Contract(ContractId),
    /// A source.
    Source(SourceId),
    /// A source revision.
    SourceRevision(SourceRevisionId),
    /// An observation.
    Observation(ObservationId),
}

impl EntityRef {
    /// The dataset path of this entity.
    #[must_use]
    pub fn address(&self) -> String {
        match self {
            Self::Provider(id) => format!("providers/{id}"),
            Self::Model(id) => format!("models/{id}"),
            Self::Offering(id) => format!("offerings/{id}"),
            Self::Surface(id) => format!("surfaces/{id}"),
            Self::Contract(id) => format!("contracts/{id}"),
            Self::Source(id) => format!("evidence.sources/{id}"),
            Self::SourceRevision(id) => format!("evidence.revisions/{id}"),
            Self::Observation(id) => format!("evidence.observations/{id}"),
        }
    }

    /// The collection this entity belongs to.
    #[must_use]
    pub fn collection(&self) -> EntityCollection {
        match self {
            Self::Provider(_) => EntityCollection::Providers,
            Self::Model(_) => EntityCollection::Models,
            Self::Offering(_) => EntityCollection::Offerings,
            Self::Surface(_) => EntityCollection::Surfaces,
            Self::Contract(_) => EntityCollection::Contracts,
            Self::Source(_) | Self::SourceRevision(_) | Self::Observation(_) => {
                EntityCollection::Evidence
            }
        }
    }

    /// The document path of this entity, as pointer segments.
    #[must_use]
    pub fn segments(&self) -> Vec<String> {
        match self {
            Self::Provider(id) => vec!["providers".to_owned(), id.to_string()],
            Self::Model(id) => vec!["models".to_owned(), id.to_string()],
            Self::Offering(id) => vec!["offerings".to_owned(), id.to_string()],
            Self::Surface(id) => vec!["surfaces".to_owned(), id.to_string()],
            Self::Contract(id) => vec!["contracts".to_owned(), id.to_string()],
            Self::Source(id) => vec!["evidence".to_owned(), "sources".to_owned(), id.to_string()],
            Self::SourceRevision(id) => {
                vec![
                    "evidence".to_owned(),
                    "revisions".to_owned(),
                    id.to_string(),
                ]
            }
            Self::Observation(id) => vec![
                "evidence".to_owned(),
                "observations".to_owned(),
                id.to_string(),
            ],
        }
    }
}

/// The canonical top-level collection of an entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityCollection {
    /// Provider records.
    Providers,
    /// Global model records.
    Models,
    /// Offerings.
    Offerings,
    /// API surfaces.
    Surfaces,
    /// Descriptive contracts.
    Contracts,
    /// Evidence records.
    Evidence,
}

impl EntityCollection {
    /// The directory or property that holds the collection.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Providers => "providers",
            Self::Models => "models",
            Self::Offerings => "offerings",
            Self::Surfaces => "surfaces",
            Self::Contracts => "contracts",
            Self::Evidence => "evidence",
        }
    }
}

/// A validated JSON Pointer (RFC 6901) into one entity.
///
/// It is an addressing representation, not mutation authority: the authority
/// classifies the address and applies its own rules.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct PropertyPointer(String);

impl<'de> Deserialize<'de> for PropertyPointer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value).map_err(serde::de::Error::custom)
    }
}

impl PropertyPointer {
    /// The pointer to the whole entity.
    pub const ROOT: &'static str = "";

    /// A pointer from `segments`, escaping `~` and `/` as the RFC requires.
    #[must_use]
    pub fn from_segments(segments: &[&str]) -> Self {
        let mut pointer = String::new();
        for segment in segments {
            pointer.push('/');
            pointer.push_str(&segment.replace('~', "~0").replace('/', "~1"));
        }
        Self(pointer)
    }

    /// Parses a pointer, checking its syntax.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidPointer`] unless it is empty or starts with `/` and
    /// every `~` is followed by `0` or `1`.
    pub fn parse(value: &str) -> Result<Self, InvalidPointer> {
        if !value.is_empty() && !value.starts_with('/') {
            return Err(InvalidPointer);
        }
        let mut characters = value.chars();
        while let Some(character) = characters.next() {
            if character == '~' && !matches!(characters.next(), Some('0' | '1')) {
                return Err(InvalidPointer);
            }
        }
        Ok(Self(value.to_owned()))
    }

    /// The pointer as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The pointer's unescaped segments.
    #[must_use]
    pub fn segments(&self) -> Vec<String> {
        self.0
            .split('/')
            .skip(1)
            .map(|segment| segment.replace("~0", "~").replace("~1", "/"))
            .collect()
    }
}

/// A malformed JSON Pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("malformed JSON pointer")]
pub struct InvalidPointer;

/// A property address: one entity and a pointer inside it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PropertyRef {
    /// The entity category and identity.
    pub entity: EntityRef,
    /// The location inside it.
    pub pointer: PropertyPointer,
}

impl<'de> Deserialize<'de> for PropertyRef {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document {
            entity: EntityRef,
            pointer: PropertyPointer,
        }

        let document = Document::deserialize(deserializer)?;
        Ok(Self {
            entity: document.entity,
            pointer: document.pointer,
        })
    }
}

impl PropertyRef {
    /// A property address.
    #[must_use]
    pub fn new(entity: EntityRef, pointer: PropertyPointer) -> Self {
        Self { entity, pointer }
    }

    /// The full canonical address.
    #[must_use]
    pub fn address(&self) -> String {
        format!("{}{}", self.entity.address(), self.pointer.as_str())
    }

    /// The document segments of this address.
    #[must_use]
    pub fn segments(&self) -> Vec<String> {
        let mut segments = self.entity.segments();
        segments.extend(self.pointer.segments());
        segments
    }
}
