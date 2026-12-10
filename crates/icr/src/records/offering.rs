//! Commercial offerings and their per-surface bindings.

use norte_core::{ModelId, ProviderId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{ContractId, ModelKey, OfferingId, SurfaceId},
    knowledge::{Knowledge, Lifecycle},
};

/// What one API surface calls an offering's model, and under which contract.
///
/// A provider may use different model identifiers on different surfaces, so a
/// binding is per surface and there is no single offering-wide model id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OfferingBinding {
    /// The surface the binding applies to.
    pub surface: SurfaceId,
    /// The model identifier that surface accepts.
    #[schemars(with = "crate::schema::ModelIdJson")]
    pub model_id: ModelId,
    /// The contract describing the surface's behavior for this binding.
    pub contract: ContractId,
}

/// An offered model on one provider.
///
/// An offering can exist while the global model identity is unconfirmed, so
/// the model field is knowledge rather than a required reference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Offering {
    /// The offering identity.
    pub id: OfferingId,
    /// The provider offering it.
    #[schemars(with = "crate::schema::ProviderIdJson")]
    pub provider: ProviderId,
    /// The global model it is believed to serve.
    pub model: Knowledge<ModelKey>,
    /// Its model identifier, per surface.
    pub bindings: Vec<OfferingBinding>,
    /// Where the offering stands commercially.
    pub lifecycle: Knowledge<Lifecycle>,
}
