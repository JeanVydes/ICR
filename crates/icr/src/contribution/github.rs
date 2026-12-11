//! Turning a GitHub pull request into a canonical contribution.
//!
//! GitHub is an interface, not a second integration authority: a pull request
//! becomes the same proposal that a human or an agent submits, and it passes
//! the same validation, review and integration. Nothing here can accept a
//! contribution; it can only normalize one.
//!
//! Payloads are untrusted data. An event is identified by its delivery
//! identity, which makes duplicate deliveries harmless, and the reviewed
//! revision is the immutable commit, never a moving branch name.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::RevisionId,
    integration::{Proposal, ProposalOrigin},
};

/// A verified contribution event from GitHub.
///
/// Constructing it requires the payload to have been authenticated by the
/// caller: this type asserts that the delivery identity and the head commit are
/// known, not that the actor is trusted for anything beyond submitting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContributionEvent {
    /// The repository, as `owner/name`.
    pub repository: String,
    /// The delivery identity, unique per webhook delivery.
    pub delivery: String,
    /// The pull request number.
    pub pull_request: u64,
    /// The immutable head commit that was reviewed.
    pub head: RevisionId,
    /// The base commit the pull request targets.
    pub base: RevisionId,
    /// The GitHub login of the actor, as reported by the payload.
    pub actor: String,
    /// The canonical proposal the pull request carries.
    pub proposal: Proposal,
}

/// What the adapter did with one delivery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// First delivery of this identity: the contribution is admitted.
    Admitted,
    /// The delivery identity was already processed with the same content.
    Duplicate,
    /// The delivery identity was already processed with different content,
    /// which is a replay or a forged delivery.
    Conflicting {
        /// The head commit admitted first.
        admitted: RevisionId,
    },
}

/// Why a delivery could not be admitted.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AdapterError {
    /// The proposal's declared base is not the pull request's base.
    #[error("the proposal is based on {proposal}, not on the pull request's {pull_request}")]
    BaseMismatch {
        /// The proposal's base.
        proposal: String,
        /// The pull request's base.
        pull_request: String,
    },
}

/// The deliveries already seen, by identity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryLog {
    seen: BTreeMap<String, RevisionId>,
}

impl DeliveryLog {
    /// An empty log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Admits one authenticated delivery.
    ///
    /// The proposal's base must be the pull request's base commit: a proposal
    /// built against another revision is not the contribution being reviewed.
    ///
    /// # Errors
    ///
    /// Returns [`AdapterError::BaseMismatch`] when the proposal was built
    /// against a different revision than the pull request targets.
    pub fn admit(&mut self, event: &ContributionEvent) -> Result<Delivery, AdapterError> {
        if event.proposal.base != event.base {
            return Err(AdapterError::BaseMismatch {
                proposal: event.proposal.base.to_string(),
                pull_request: event.base.to_string(),
            });
        }
        match self.seen.get(&event.delivery) {
            Some(admitted) if *admitted == event.head => Ok(Delivery::Duplicate),
            Some(admitted) => Ok(Delivery::Conflicting {
                admitted: admitted.clone(),
            }),
            None => {
                self.seen.insert(event.delivery.clone(), event.head.clone());
                Ok(Delivery::Admitted)
            }
        }
    }
}

/// The contribution origin of a pull request.
///
/// A human contributor and an automated actor differ in attribution only: both
/// produce the same proposal kind, and neither gains a privileged path.
#[must_use]
pub fn origin_for(event: &ContributionEvent, automated: bool) -> ProposalOrigin {
    if automated {
        ProposalOrigin::Research {
            agent: event.actor.clone(),
            run: format!("github/{}#{}", event.repository, event.pull_request),
        }
    } else {
        ProposalOrigin::Human {
            contributor: event.actor.clone(),
        }
    }
}
