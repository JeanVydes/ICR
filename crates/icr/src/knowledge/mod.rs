//! What the Registry knows, and how it knows it.

mod claim;
mod lifecycle;
mod scope;
mod state;

pub use claim::{Claim, DisputedClaim};
pub use lifecycle::Lifecycle;
pub use scope::{
    Applicability, ApplicabilityError, ConditionId, ScopedKnowledge, ValidityInterval,
    earliest_validity_bound,
};
pub use state::Knowledge;

use thiserror::Error;

/// A knowledge value that cannot be represented.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum KnowledgeError {
    /// A dispute needs at least two distinct values.
    #[error("a disputed claim needs at least two distinct alternatives")]
    InsufficientAlternatives,
}
