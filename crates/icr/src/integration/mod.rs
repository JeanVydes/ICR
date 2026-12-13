//! Proposals and their atomic integration into a candidate Registry.
//!
//! One authority decides what a mutation may do. A proposal addresses a
//! property with a JSON Pointer, but the address is only that: the authority
//! classifies it against the record, and only a semantic operation may change
//! knowledge. Integration never touches Git, the network or operational
//! storage, and a failed proposal leaves the base Registry unchanged.

pub mod admission;
mod ancestor;
mod apply;
mod authority;
mod document;
mod entity;
mod error;
mod guard;
pub mod knowledge_document;
mod mutation;
mod mutation_apply;
mod overlap;
mod partial;
mod proposal;
mod semantic;

pub use admission::{Admission, Semantics};
pub use ancestor::apply_ancestor;
pub use apply::integrate;
pub use authority::{SemanticTarget, classify, is_knowledge_document};
pub use document::{NavigationError, parse_index};
pub use entity::{EntityCollection, EntityRef, InvalidPointer, PropertyPointer, PropertyRef};
pub use error::{ChangeDisposition, ChangeReport, IntegratedProposal, IntegrationError};
pub use mutation::Mutation;
pub use overlap::{MAX_CHANGES, Overlap, OverlapKind, overlaps};
pub use partial::merge_partial;
pub use proposal::{
    CandidateState, ExpectedState, MAX_PAYLOAD_BYTES, MAX_PAYLOAD_DEPTH, PROPOSAL_SCHEMA_VERSION,
    PayloadError, PropertyKnowledge, Proposal, ProposalId, ProposalOrigin, ProposalPayload,
    ProposedChange,
};
pub use semantic::{KnowledgeOperation, apply as apply_knowledge_operation};
