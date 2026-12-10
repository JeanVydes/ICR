//! References to the evidence supporting a claim.
//!
//! There is one authoritative representation of an evidence reference,
//! [`EvidenceRef`], and one authoritative evidence collection,
//! [`EvidenceRefs`]. A source URL alone is never sufficient: a reference names
//! a captured source revision and a location inside it, or a recorded
//! observation and the assertion it evaluated.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de};
use thiserror::Error;

use crate::identity::{ObservationId, SourceRevisionId};

/// Where inside a source revision an assertion was read.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceLocator {
    /// A section, identified by its heading.
    Section {
        /// The section heading.
        heading: String,
    },
    /// A location inside a JSON document, by RFC 6901 pointer.
    JsonPointer {
        /// The pointer, such as `/data/0/context_window`.
        pointer: String,
    },
    /// A line range in a repository file.
    RepositoryFile {
        /// The path within the repository.
        path: String,
        /// The first line, 1-based and inclusive.
        start_line: u32,
        /// The last line, 1-based and inclusive.
        end_line: u32,
    },
}

/// A reference to the evidence supporting a claim.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EvidenceRef {
    /// A specific location within a source revision.
    Source {
        /// Captured source revision.
        revision: SourceRevisionId,
        /// Location within that revision.
        locator: SourceLocator,
    },
    /// An assertion evaluated by a recorded observation.
    Observation {
        /// Recorded experimental observation.
        observation: ObservationId,
        /// Assertion identifier within the observation.
        assertion: String,
    },
}

/// An empty or otherwise invalid evidence collection.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum EvidenceError {
    /// An established claim needs at least one evidence reference.
    #[error("an established claim needs at least one evidence reference")]
    Empty,
}

/// A non-empty, deduplicated set of evidence references.
///
/// Ordering is deterministic, so two collections of the same references are
/// equal regardless of insertion order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct EvidenceRefs {
    entries: BTreeSet<EvidenceRef>,
}

impl EvidenceRefs {
    /// A collection of exactly `entries`.
    ///
    /// # Errors
    ///
    /// Returns [`EvidenceError::Empty`] when `entries` is empty.
    pub fn new(entries: impl IntoIterator<Item = EvidenceRef>) -> Result<Self, EvidenceError> {
        let entries: BTreeSet<EvidenceRef> = entries.into_iter().collect();
        if entries.is_empty() {
            return Err(EvidenceError::Empty);
        }
        Ok(Self { entries })
    }

    /// The references, in deterministic order.
    pub fn iter(&self) -> impl Iterator<Item = &EvidenceRef> {
        self.entries.iter()
    }

    /// Whether a reference is already present.
    #[must_use]
    pub fn contains(&self, entry: &EvidenceRef) -> bool {
        self.entries.contains(entry)
    }

    /// How many distinct references the collection holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the collection is empty, which a validated one never is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Adds every reference of `other`.
    pub fn extend(&mut self, other: &Self) {
        self.entries.extend(other.entries.iter().cloned());
    }
}

impl<'de> Deserialize<'de> for EvidenceRefs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries = BTreeSet::<EvidenceRef>::deserialize(deserializer)?;
        Self::new(entries).map_err(de::Error::custom)
    }
}
