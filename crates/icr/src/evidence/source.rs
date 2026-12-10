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
///
/// Observations are produced by the verification executor, never asserted by
/// a research model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObservationRecord {
    /// The observation identity.
    pub id: crate::identity::ObservationId,
    /// The probe that produced it.
    pub probe: crate::identity::ProbeId,
    /// The provider, model identifier and surface it applied to.
    pub target: VerificationScope,
    /// When it was observed.
    pub observed_at: jiff::Timestamp,
    /// The assertions the observation evaluated, each with its outcome.
    pub assertions: Vec<AssertionRecord>,
    /// Sanitized artifact references.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<String>,
}

/// What one observation applied to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerificationScope {
    /// The provider.
    #[schemars(with = "crate::schema::ProviderIdJson")]
    pub provider: norte_core::ProviderId,
    /// The provider's model identifier.
    #[schemars(with = "crate::schema::ModelIdJson")]
    pub model_id: norte_core::ModelId,
    /// The API surface.
    pub surface: SurfaceId,
}

/// One evaluated assertion and its outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssertionRecord {
    /// The assertion identifier referenced by evidence.
    pub id: String,
    /// What was concluded.
    pub outcome: AssertionOutcome,
}

/// The conclusion of one assertion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum AssertionOutcome {
    /// The expected structure was observed.
    Passed,
    /// The observation did not establish the assertion.
    Inconclusive {
        /// Why it could not be decided.
        reason: String,
    },
    /// Negative evidence under a recorded scope.
    Failed {
        /// What was observed.
        reason: String,
    },
    /// The assertion was not executed.
    Skipped {
        /// Why it was not executed.
        reason: String,
    },
}

/// The evidence records a dataset can reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidenceIndex {
    /// Known sources, keyed by identity.
    pub sources: std::collections::BTreeMap<SourceId, Source>,
    /// Captured source revisions, keyed by identity.
    pub revisions: std::collections::BTreeMap<SourceRevisionId, SourceRevision>,
    /// Recorded observations, keyed by identity.
    pub observations: std::collections::BTreeMap<crate::identity::ObservationId, ObservationRecord>,
}
