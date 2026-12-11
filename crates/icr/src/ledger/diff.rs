//! Semantic differences between two validated Registries.
//!
//! A diff compares meaning, not text: it reads the typed [`Registry`] API
//! rather than the keys of a serialized document. Reformatting, reordered
//! object keys or reordered evidence therefore cannot appear as a change, and
//! every difference is classified at the domain boundary that owns it:
//!
//! - entities are matched by identity key, never by position;
//! - a knowledge property is compared as knowledge, so a state transition is
//!   one change and a changed value is distinct from changed evidence;
//! - evidence collections are compared as sets of references, keeping an
//!   addition and a removal that happen together;
//! - the `evidence` index is compared as sources, revisions and observations,
//!   each keyed by identity.
//!
//! The result is a pure function of the two Registries, ordered by address.

mod address;
mod change;
mod contract;
mod evidence;
mod generation;
mod knowledge;
mod records;
mod scope;
mod sink;
mod wire;

use crate::{Registry, canonical::CanonicalError, identity::RevisionId};

pub use address::ChangeAddress;
pub use change::SemanticChange;

use sink::ChangeSink;

/// Every semantic change between two revisions.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    let mut sink = ChangeSink::new();
    records::compare_providers(before.providers(), after.providers(), &mut sink)?;
    records::compare_models(before.models(), after.models(), &mut sink)?;
    records::compare_offerings(before.offerings(), after.offerings(), &mut sink)?;
    records::compare_surfaces(before.surfaces(), after.surfaces(), &mut sink)?;
    contract::compare_contracts(before.contracts(), after.contracts(), &mut sink)?;
    evidence::compare(before.evidence(), after.evidence(), &mut sink)?;
    Ok(ChangeSet {
        from,
        to,
        changes: sink.finish(),
    })
}

/// Reports an optional field that appeared, disappeared or changed.
fn compare_optional<T: serde::Serialize + PartialEq>(
    address: &ChangeAddress,
    segment: &str,
    before: Option<&T>,
    after: Option<&T>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    if before != after {
        sink.push(SemanticChange::ValueChanged {
            target: address.with_segments(&[segment]),
            before: before.map(sink::render).transpose()?,
            after: after.map(sink::render).transpose()?,
        });
    }
    Ok(())
}
