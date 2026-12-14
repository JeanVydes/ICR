//! What was already admitted, by proposal identity and canonical content.
//!
//! This is an admission guard, not a revision ledger: Git remains the history
//! of accepted work. An identity is bound to the canonical digest of the
//! proposal first admitted under it, so identical replay and conflicting reuse
//! are distinguishable.

use std::collections::BTreeMap;

use crate::{
    canonical::{CanonicalError, canonical_digest},
    integration::{IntegrationError, Proposal, ProposalId},
};

/// Proposal identities admitted during one in-memory integration session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Semantics {
    admitted: BTreeMap<ProposalId, String>,
}

impl Semantics {
    /// An empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The content digest admitted under `id`, if any.
    #[must_use]
    pub fn admitted(&self, id: &ProposalId) -> Option<&str> {
        self.admitted.get(id).map(String::as_str)
    }

    /// The canonical content digest of the full proposal, including its Git base.
    ///
    /// # Errors
    ///
    /// Returns [`IntegrationError::Canonical`] if the proposal has no canonical
    /// form.
    pub fn digest(&self, proposal: &Proposal) -> Result<String, IntegrationError> {
        let value = serde_json::to_value(proposal).map_err(IntegrationError::Encode)?;
        canonical_digest(&value)
            .map(norte::Digest::to_hex)
            .map_err(|error: CanonicalError| IntegrationError::Canonical(error))
    }

    /// Admits `proposal`, binding its identity to its content.
    ///
    /// # Errors
    ///
    /// Returns [`IntegrationError::ProposalIdentityReused`] when the identity
    /// was already bound to different content.
    pub fn admit(&mut self, proposal: &Proposal) -> Result<(), IntegrationError> {
        match decide(self, proposal)? {
            Admission::First => {
                let digest = self.digest(proposal)?;
                self.admitted.insert(proposal.id.clone(), digest);
                Ok(())
            }
            Admission::ExactReplay => Ok(()),
            Admission::ConflictingReuse { admitted } => {
                Err(IntegrationError::ProposalIdentityReused {
                    id: proposal.id.clone(),
                    admitted,
                    received: self.digest(proposal)?,
                })
            }
        }
    }
}

/// How a proposal identity relates to what was already admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admission {
    /// Never seen before.
    First,
    /// The same identity with the same canonical content.
    ExactReplay,
    /// The same identity with different content.
    ConflictingReuse {
        /// The content digest admitted under that identity.
        admitted: String,
    },
}

/// The admission decision for `proposal`.
///
/// # Errors
///
/// Returns [`IntegrationError::Canonical`] if the proposal has no canonical
/// form.
pub fn decide(admissions: &Semantics, proposal: &Proposal) -> Result<Admission, IntegrationError> {
    match admissions.admitted(&proposal.id) {
        None => Ok(Admission::First),
        Some(admitted) if admitted == admissions.digest(proposal)? => Ok(Admission::ExactReplay),
        Some(admitted) => Ok(Admission::ConflictingReuse {
            admitted: admitted.to_owned(),
        }),
    }
}
