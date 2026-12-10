//! Canonical Registry records, each owned by exactly one module.

mod contract;
mod contract_record;
mod model;
mod offering;
mod provider;
mod surface;
mod wire;

pub use contract::{
    ContractReference, GenerationContract, GenerationLimits, ModalityKnowledge, ReasoningKnowledge,
    StreamingKnowledge, ToolKnowledge,
};
pub use contract_record::{Contract, GenerationKnowledge};
pub use model::ModelRecord;
pub use offering::{Offering, OfferingBinding};
pub use provider::{Documentation, Provider};
pub use surface::{ApiSurface, RouteKnowledge};
pub use wire::{
    ExtensionDocument, Extensions, OperationDescription, QuirkAssertion, QuirkConflict,
    QuirkKnowledge, WireContract,
};
