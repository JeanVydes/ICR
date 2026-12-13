//! A descriptive contract: what one offering on one surface is known to do.

use norte_types::InferenceOperation;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::{ContractId, SurfaceId},
    knowledge::Knowledge,
    records::{GenerationContract, WireContract},
};

/// A descriptive contract for one offering binding.
///
/// It is not executable: a `VendorProfile` is produced only after resolution
/// and the attachment of authorized credentials.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// The contract identity.
    pub id: ContractId,
    /// The surface it describes.
    pub surface: SurfaceId,
    /// The wire it speaks, as described.
    pub wire: WireContract,
    /// The operations it exposes.
    pub operations: Vec<InferenceOperation>,
    /// When the contract applies, if restricted.
    #[serde(default)]
    pub applicability: crate::knowledge::Applicability,
    /// Generation behavior, when the surface performs generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<GenerationContract>,
    /// Known deviations from the wire.
    #[serde(default)]
    pub quirks: crate::records::QuirkKnowledge,
    /// Extensions at genuinely open boundaries.
    #[serde(default, skip_serializing_if = "crate::records::Extensions::is_empty")]
    pub extensions: crate::records::Extensions,
}

/// A contract's generation behavior, as knowledge rather than a record.
pub type GenerationKnowledge = Knowledge<GenerationContract>;
