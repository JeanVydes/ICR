//! Canonical Registry records, each owned by exactly one module.

mod contract;
mod contract_record;
mod facts;
mod model;
mod selectors;
pub use facts::{OperationFact, RequiredReasoning};
pub use selectors::*;
mod offering;
mod provider;
mod quirk;
mod surface;
mod wire;

pub use contract::{
    ContractReference, GenerationContract, GenerationLimits, ModalityKnowledge, OutputSupport,
    ReasoningKnowledge, StreamingKnowledge, ToolKnowledge,
};
pub use contract_record::{Contract, GenerationKnowledge};
pub use model::ModelRecord;
pub use offering::{Offering, OfferingBinding};
pub use provider::{Documentation, Provider};
pub use quirk::{
    QuirkCategory, QuirkRelation, applies_to, effective_for, effective_for_excluding,
    quirk_category, relate, semantic_quirk_category, structural_inconsistency,
};
pub use surface::{ApiSurface, RouteKnowledge};
pub use wire::{
    ExtensionDocument, Extensions, OperationDescription, QuirkAssertion, QuirkConflict,
    QuirkKnowledge, WireContract,
};
