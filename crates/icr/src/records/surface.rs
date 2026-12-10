//! A provider API surface and the routes it exposes.

use std::collections::BTreeMap;

use norte_core::{ProviderId, WireFamily};
use norte_types::Endpoint;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{identity::SurfaceId, knowledge::Knowledge};

/// Route paths of one surface, by protocol endpoint.
///
/// A route may be unknown or disputed, which Norte's resolved `Endpoints` map
/// cannot express; that map is produced only after resolution.
pub type RouteKnowledge = BTreeMap<Endpoint, Knowledge<String>>;

/// A concrete provider API surface.
///
/// The [`SurfaceId`] identifies a particular deployment of a wire, whereas
/// Norte's [`Endpoint`] is protocol route vocabulary shared by every provider
/// speaking that wire.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApiSurface {
    /// The surface identity.
    pub id: SurfaceId,
    /// The provider that operates it.
    #[schemars(with = "crate::schema::ProviderIdJson")]
    pub provider: ProviderId,
    /// The wire family it speaks.
    #[schemars(with = "crate::schema::WireFamilyJson")]
    pub wire: WireFamily,
    /// The base URL requests are sent to.
    pub base_url: Knowledge<url::Url>,
    /// The routes it exposes.
    pub routes: RouteKnowledge,
}
