//! The outcomes of a resolution.

use norte_types::InferenceOperation;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{ContractId, OfferingId, SurfaceId},
    knowledge::Knowledge,
    records::{GenerationContract, QuirkAssertion},
    resolution::PropertyProvenance,
};

/// The effective contract of one binding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolvedContract {
    /// The offering.
    pub offering: OfferingId,
    /// The surface.
    pub surface: SurfaceId,
    /// The contract that describes it.
    pub contract: ContractId,
    /// The provider's model identifier on that surface.
    #[schemars(with = "crate::schema::ModelIdJson")]
    pub model_id: norte_core::ModelId,
    /// The wire family.
    #[schemars(with = "crate::schema::WireFamilyJson")]
    pub wire: norte_core::WireFamily,
    /// The operation.
    pub operation: InferenceOperation,
    /// The base URL, when known.
    pub base_url: Knowledge<url::Url>,
    /// The route of the operation, when known.
    pub route: Knowledge<String>,
    /// Effective generation knowledge, for a generation operation only.
    ///
    /// It is absent for another operation, whose operation-specific knowledge
    /// is not fabricated from unrelated generation properties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<GenerationContract>,
    /// Every compatible asserted quirk, with its provenance.
    pub quirks: Vec<QuirkAssertion>,
    /// Property-level provenance, in canonical order.
    pub provenance: Vec<PropertyProvenance>,
    /// What could not be resolved and why.
    pub unresolved: Vec<String>,
}

/// More than one applicable binding remains possible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AmbiguousBinding {
    /// The candidate contracts.
    pub candidates: Vec<ContractId>,
}

/// Why no binding matches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NotApplicableReason {
    /// The offering does not exist.
    UnknownOffering {
        /// The requested offering.
        offering: OfferingId,
    },
    /// The offering has no binding for the surface.
    NoBinding {
        /// The requested surface.
        surface: SurfaceId,
    },
    /// The bound contract does not exist.
    UnknownContract {
        /// The missing contract.
        contract: ContractId,
    },
    /// The contract does not expose the operation.
    UnsupportedOperation {
        /// The requested operation.
        operation: InferenceOperation,
    },
    /// The contract's applicability excludes the requested conditions or time.
    OutsideApplicability {
        /// The requested surface.
        surface: SurfaceId,
    },
}

/// The result of a resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ResolutionOutcome {
    /// A descriptive contract with its known and unknown properties.
    Resolved(Box<ResolvedContract>),
    /// More than one applicable binding remains possible.
    Ambiguous(AmbiguousBinding),
    /// No binding matches the requested scope.
    NotApplicable(NotApplicableReason),
}
