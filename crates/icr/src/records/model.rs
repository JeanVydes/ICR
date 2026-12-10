//! Global model identities.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::ModelKey,
    knowledge::{Knowledge, Lifecycle},
};

/// A model record: global identity, deliberately distinct from Norte's
/// executable `Model` trait.
///
/// Its global [`ModelKey`] is not Norte's `ModelId`: `ModelId` is the
/// identifier a provider accepts, which an offering binding records per API
/// surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelRecord {
    /// The global Registry identity of the model.
    pub key: ModelKey,
    /// The model's name as its developer uses it.
    pub name: String,
    /// Where the model stands.
    pub lifecycle: Knowledge<Lifecycle>,
}
