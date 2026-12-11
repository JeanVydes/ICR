//! Accumulating changes and rendering values canonically.
//!
//! Values are rendered through the same canonical JSON representation the
//! Registry digests use, so two equal values always render identically and a
//! rendering never depends on serialization key order.

use crate::canonical::{CanonicalError, canonical_json};

use super::SemanticChange;

/// Records changes while they are produced.
#[derive(Default)]
pub(super) struct ChangeSink {
    changes: Vec<SemanticChange>,
}

impl ChangeSink {
    /// An empty sink.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Records one change.
    pub(super) fn push(&mut self, change: SemanticChange) {
        self.changes.push(change);
    }

    /// The changes in address order, which is deterministic because addresses
    /// and variants both order totally.
    pub(super) fn finish(mut self) -> Vec<SemanticChange> {
        self.changes.sort();
        self.changes
    }
}

/// The canonical text of a serializable value.
///
/// # Errors
///
/// Returns [`CanonicalError`] if the value cannot be serialized or has no
/// canonical representation, which a validated Registry never does.
pub(super) fn render<T: serde::Serialize>(value: &T) -> Result<String, CanonicalError> {
    let document = serde_json::to_value(value).map_err(|_| CanonicalError::TooDeep {
        limit: crate::canonical::MAX_DEPTH,
    })?;
    canonical_json(&document)
}
