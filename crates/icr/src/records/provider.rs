//! Provider records.

use norte_core::ProviderId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    identity::SourceId,
    knowledge::{Knowledge, Lifecycle},
};

/// A provider's documentation, as the sources that carry it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Documentation {
    /// The sources of the provider's documentation.
    pub sources: Vec<SourceId>,
}

/// A provider: a service identity, not a catalog owner holding model copies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    /// The provider identity, reused from Norte's validated provider name.
    #[schemars(with = "crate::schema::ProviderIdJson")]
    pub id: ProviderId,
    /// The provider's public name.
    pub name: String,
    /// The provider's website, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<url::Url>,
    /// The sources of its documentation.
    #[serde(default)]
    pub documentation: Documentation,
    /// Where the provider stands commercially.
    pub lifecycle: Knowledge<Lifecycle>,
}
