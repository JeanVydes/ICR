//! Source identity and what was actually retrieved from it.

use norte_core::Digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::identity::{SourceId, SourceRevisionId, SurfaceId};

/// Where a source lives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceLocation {
    /// A web page.
    Web {
        /// Its URL.
        url: url::Url,
    },
    /// A file in a repository.
    Repository {
        /// The repository URL.
        repository: url::Url,
        /// The path within it.
        path: String,
    },
    /// A route of a provider API surface.
    Api {
        /// The surface.
        surface: SurfaceId,
        /// The protocol endpoint.
        route: norte_types::Endpoint,
    },
}

/// Who published a source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublisherIdentity {
    /// The publisher's name.
    pub name: String,
    /// The publisher's site, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<url::Url>,
}

/// A source: a publisher and a location, independent of when it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// The source identity.
    pub id: SourceId,
    /// Who published it.
    pub publisher: PublisherIdentity,
    /// Where it lives.
    pub location: SourceLocation,
}

/// An immutable capture of a source at one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceRevision {
    /// The revision identity.
    pub id: SourceRevisionId,
    /// The source it was retrieved from.
    pub source: SourceId,
    /// When it was retrieved.
    pub retrieved_at: jiff::Timestamp,
    /// The SHA-256 of the captured artifact.
    #[schemars(with = "crate::schema::DigestJson")]
    pub digest: Digest,
    /// The URL actually retrieved, after redirects.
    pub effective_url: url::Url,
    /// The upstream commit, for a repository source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream_revision: Option<crate::identity::RevisionId>,
}

/// A recorded observation, referenced by evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObservationRecord {
    /// The observation identity.
    pub id: crate::identity::ObservationId,
    /// The assertions the observation evaluated.
    pub assertions: Vec<String>,
}

/// The evidence records a dataset can reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidenceIndex {
    /// Captured source revisions, keyed by identity.
    pub revisions: std::collections::BTreeMap<SourceRevisionId, SourceRevision>,
    /// Recorded observations, keyed by identity.
    pub observations: std::collections::BTreeMap<crate::identity::ObservationId, ObservationRecord>,
}
