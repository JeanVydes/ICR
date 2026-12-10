//! Semantic differences between two validated Registries.
//!
//! A diff compares meaning, not text: it walks the canonical JSON of both
//! documents, so reformatting, reordered object keys or reordered evidence
//! cannot appear as a knowledge change. It distinguishes a changed value from
//! added evidence, a new dispute from a resolved one, and a changed
//! applicability from a changed value.

use serde::{Deserialize, Serialize};

use crate::{
    Registry,
    canonical::{CanonicalError, canonical_json},
    identity::RevisionId,
};

/// One semantic change between two revisions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum SemanticChange {
    /// A record appeared.
    EntityAdded {
        /// Its address.
        target: String,
    },
    /// A record disappeared.
    EntityRemoved {
        /// Its address.
        target: String,
    },
    /// A property appeared.
    PropertyAdded {
        /// Its address.
        target: String,
        /// Its new value, canonicalized.
        value: String,
    },
    /// A property disappeared.
    PropertyRemoved {
        /// Its address.
        target: String,
        /// Its previous value, canonicalized.
        value: String,
    },
    /// An established value changed.
    ValueChanged {
        /// Its address.
        target: String,
        /// The previous value, canonicalized.
        before: String,
        /// The new value, canonicalized.
        after: String,
    },
    /// Knowledge went from unknown to established.
    UnknownToEstablished {
        /// Its address.
        target: String,
        /// The established value, canonicalized.
        value: String,
    },
    /// Knowledge went from established to disputed.
    EstablishedToDisputed {
        /// Its address.
        target: String,
    },
    /// A dispute was resolved to one value.
    DisputeResolved {
        /// Its address.
        target: String,
        /// The resolved value, canonicalized.
        value: String,
    },
    /// Only supporting evidence was added to an equal claim.
    EvidenceAdded {
        /// Its address.
        target: String,
        /// How many references were added.
        added: usize,
    },
    /// Only supporting evidence was removed.
    EvidenceRemoved {
        /// Its address.
        target: String,
        /// How many references were removed.
        removed: usize,
    },
    /// The applicability scope changed.
    ApplicabilityChanged {
        /// Its address.
        target: String,
    },
    /// The validity interval changed.
    ValidityChanged {
        /// Its address.
        target: String,
    },
    /// The commercial lifecycle changed.
    LifecycleChanged {
        /// Its address.
        target: String,
    },
    /// Wire or operation support changed.
    WireSupportChanged {
        /// Its address.
        target: String,
    },
}

impl SemanticChange {
    /// The address this change concerns.
    #[must_use]
    pub fn target(&self) -> &str {
        match self {
            Self::EntityAdded { target }
            | Self::EntityRemoved { target }
            | Self::PropertyAdded { target, .. }
            | Self::PropertyRemoved { target, .. }
            | Self::ValueChanged { target, .. }
            | Self::UnknownToEstablished { target, .. }
            | Self::EstablishedToDisputed { target }
            | Self::DisputeResolved { target, .. }
            | Self::EvidenceAdded { target, .. }
            | Self::EvidenceRemoved { target, .. }
            | Self::ApplicabilityChanged { target }
            | Self::ValidityChanged { target }
            | Self::LifecycleChanged { target }
            | Self::WireSupportChanged { target } => target,
        }
    }
}

/// Every semantic change between two revisions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSet {
    /// The earlier revision.
    pub from: RevisionId,
    /// The later revision.
    pub to: RevisionId,
    /// The changes, in canonical address order.
    pub changes: Vec<SemanticChange>,
}

/// Computes the changes from `before` to `after`.
///
/// # Errors
///
/// Returns [`CanonicalError`] if a value has no canonical representation,
/// which a validated Registry never does.
pub fn diff(
    before: &Registry,
    after: &Registry,
    from: RevisionId,
    to: RevisionId,
) -> Result<ChangeSet, CanonicalError> {
    let before = before.canonical_document()?;
    let after = after.canonical_document()?;
    let mut changes = Vec::new();
    crate::ledger::walk::walk(&before, &after, &mut Vec::new(), &mut changes);
    changes.sort_by(|left, right| {
        left.target()
            .cmp(right.target())
            .then_with(|| format!("{left:?}").cmp(&format!("{right:?}")))
    });
    Ok(ChangeSet { from, to, changes })
}

/// The canonical JSON of a validated Registry.
trait CanonicalDocument {
    /// Its canonical JSON.
    ///
    /// # Errors
    ///
    /// Returns [`CanonicalError`] if a value has no canonical representation.
    fn canonical_document(&self) -> Result<serde_json::Value, CanonicalError>;
}

impl CanonicalDocument for Registry {
    fn canonical_document(&self) -> Result<serde_json::Value, CanonicalError> {
        let value = serde_json::to_value(self).map_err(|error| CanonicalError::Serialize {
            message: error.to_string(),
        })?;
        // Normalizing through canonical text removes key order and formatting.
        let text = canonical_json(&value)?;
        serde_json::from_str(&text).map_err(|error| CanonicalError::Decode {
            message: error.to_string(),
        })
    }
}
