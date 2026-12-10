//! Proposals and their atomic integration into a candidate Registry.
//!
//! A proposal is machine-produced intent with preconditions; the integration
//! authority turns it into a validated candidate or a typed failure. It never
//! touches Git, the network or operational storage, and a failed proposal
//! leaves the base Registry unchanged.

mod apply;
mod document;
mod entity;
mod error;
mod evidence;
mod proposal;

pub use apply::integrate;
pub use document::NavigationError;
pub use entity::{EntityCollection, EntityRef, InvalidPointer, PropertyPointer, PropertyRef};
pub use error::{ChangeDisposition, ChangeReport, IntegratedProposal, IntegrationError};
pub use proposal::{
    CandidateState, ExpectedState, Mutation, PROPOSAL_SCHEMA_VERSION, PropertyKnowledge, Proposal,
    ProposalId, ProposalOrigin, ProposalPayload, ProposedChange,
};
