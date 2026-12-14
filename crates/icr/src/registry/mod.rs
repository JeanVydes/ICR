//! Loading and validating the canonical dataset.
//!
//! Loading parses a bounded dataset; validation then checks it as one coherent
//! graph and produces the immutable [`Registry`]. A malformed dataset never
//! yields a partially usable Registry: every record is parsed first, and every
//! cross-entity check runs before the value is returned.

mod error;
mod loader;
mod strict_json;
mod validate;
mod validate_contract;
mod validate_evidence;
mod validate_facts;
mod validate_model;

pub use error::RegistryError;
pub use loader::{DatasetManifest, read_json};
pub use strict_json::parse_unique;
pub use validate::{validate_offering, validate_registry};
pub use validate_contract::validate_contract;
pub use validate_evidence::{check_evidence, check_evidence_ref, check_knowledge_evidence};
pub use validate_model::check_model_knowledge;

use std::collections::BTreeMap;

use norte::ProviderId;

use crate::{
    evidence::EvidenceIndex,
    identity::{ContractId, ModelKey, OfferingId, SurfaceId},
    knowledge::Knowledge,
    records::{ApiSurface, Contract, ModelRecord, Offering, Provider},
};

/// The provider records, keyed by provider identity.
pub type ProviderIndex = BTreeMap<ProviderId, Provider>;

/// The global model records, keyed by model key.
pub type ModelIndex = BTreeMap<ModelKey, ModelRecord>;

/// The offerings, keyed by offering identity.
pub type OfferingIndex = BTreeMap<OfferingId, Offering>;

/// The provider API surfaces, keyed by surface identity.
pub type SurfaceIndex = BTreeMap<SurfaceId, ApiSurface>;

/// The descriptive contracts, keyed by contract identity.
pub type ContractIndex = BTreeMap<ContractId, Contract>;

/// Known context-window sizes, in tokens.
pub type ContextWindowKnowledge = Knowledge<u64>;

/// A validated dataset, immutable after loading.
///
/// It has no derived `Deserialize`: the only way to obtain one from JSON is
/// [`Registry::try_from`], which rebuilds the graph through
/// [`Registry::validate`]. Its serialized form is [`RegistryDocument`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Registry {
    providers: ProviderIndex,
    models: ModelIndex,
    offerings: OfferingIndex,
    surfaces: SurfaceIndex,
    contracts: ContractIndex,
    evidence: EvidenceIndex,
}

/// The serialized form of a [`Registry`]: the same records, accepted only
/// through graph validation.
#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegistryDocument {
    providers: ProviderIndex,
    models: ModelIndex,
    offerings: OfferingIndex,
    surfaces: SurfaceIndex,
    contracts: ContractIndex,
    evidence: EvidenceIndex,
}

impl<'de> serde::Deserialize<'de> for Registry {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let document = RegistryDocument::deserialize(deserializer)?;
        Self::validate(
            document.providers,
            document.models,
            document.offerings,
            document.surfaces,
            document.contracts,
            document.evidence,
        )
        .map_err(serde::de::Error::custom)
    }
}

impl Registry {
    /// Serializes a validated Registry into its canonical dataset file layout.
    ///
    /// The returned relative paths and pretty-printed JSON bytes are stable
    /// for the same Registry and can be written by Rust consumers without
    /// depending on the CLI.
    ///
    /// # Errors
    ///
    /// Returns the first JSON serialization error.
    pub fn materialized_files(&self) -> Result<BTreeMap<String, Vec<u8>>, serde_json::Error> {
        let mut files = BTreeMap::new();
        insert_json(
            &mut files,
            "manifest.json",
            &serde_json::json!({"schema_version":"0.1.0","format":"icr"}),
        )?;
        insert_records(&mut files, "providers", &self.providers)?;
        insert_records(&mut files, "models", &self.models)?;
        insert_records(&mut files, "offerings", &self.offerings)?;
        insert_records(&mut files, "surfaces", &self.surfaces)?;
        insert_records(&mut files, "contracts", &self.contracts)?;
        insert_json(&mut files, "evidence.json", &self.evidence)?;
        Ok(files)
    }

    /// Loads and validates the dataset rooted at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`RegistryError`] when a record is missing, unreadable,
    /// oversized, malformed or fails validation.
    pub fn load(path: &std::path::Path) -> Result<Self, RegistryError> {
        loader::load(path)
    }

    /// Validates already parsed records as one dataset.
    ///
    /// # Errors
    ///
    /// Returns the first violation found.
    pub fn validate(
        providers: ProviderIndex,
        models: ModelIndex,
        offerings: OfferingIndex,
        surfaces: SurfaceIndex,
        contracts: ContractIndex,
        evidence: EvidenceIndex,
    ) -> Result<Self, RegistryError> {
        validate::validate_registry(providers, models, offerings, surfaces, contracts, evidence)
    }

    /// Builds a Registry from parts that validation has already checked.
    pub(crate) fn from_validated(
        providers: ProviderIndex,
        models: ModelIndex,
        offerings: OfferingIndex,
        surfaces: SurfaceIndex,
        contracts: ContractIndex,
        evidence: EvidenceIndex,
    ) -> Self {
        Self {
            providers,
            models,
            offerings,
            surfaces,
            contracts,
            evidence,
        }
    }

    /// The validated providers.
    #[must_use]
    pub const fn providers(&self) -> &ProviderIndex {
        &self.providers
    }

    /// The validated model records.
    #[must_use]
    pub const fn models(&self) -> &ModelIndex {
        &self.models
    }

    /// The validated offerings.
    #[must_use]
    pub const fn offerings(&self) -> &OfferingIndex {
        &self.offerings
    }

    /// The validated surfaces.
    #[must_use]
    pub const fn surfaces(&self) -> &SurfaceIndex {
        &self.surfaces
    }

    /// The descriptive contracts.
    #[must_use]
    pub const fn contracts(&self) -> &ContractIndex {
        &self.contracts
    }

    /// The evidence records.
    #[must_use]
    pub const fn evidence(&self) -> &EvidenceIndex {
        &self.evidence
    }

    /// A one-line description of what was validated, for CLI presentation.
    #[must_use]
    pub fn validation_summary(&self) -> ValidationSummary {
        ValidationSummary {
            providers: self.providers.len(),
            models: self.models.len(),
            offerings: self.offerings.len(),
            surfaces: self.surfaces.len(),
            contracts: self.contracts.len(),
            source_revisions: self.evidence.revisions.len(),
            observations: self.evidence.observations.len(),
        }
    }
}

fn insert_records<K, T>(
    files: &mut BTreeMap<String, Vec<u8>>,
    directory: &str,
    records: &BTreeMap<K, T>,
) -> Result<(), serde_json::Error>
where
    K: std::fmt::Display + Ord,
    T: serde::Serialize,
{
    for (id, record) in records {
        insert_json(files, &format!("{directory}/{id}.json"), record)?;
    }
    Ok(())
}

fn insert_json<T: serde::Serialize>(
    files: &mut BTreeMap<String, Vec<u8>>,
    path: &str,
    value: &T,
) -> Result<(), serde_json::Error> {
    files.insert(path.to_owned(), serde_json::to_vec_pretty(value)?);
    Ok(())
}

/// The counts a successful validation reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationSummary {
    /// Provider records.
    pub providers: usize,
    /// Global model records.
    pub models: usize,
    /// Offerings.
    pub offerings: usize,
    /// API surfaces.
    pub surfaces: usize,
    /// Descriptive contracts.
    pub contracts: usize,
    /// Captured source revisions.
    pub source_revisions: usize,
    /// Recorded observations.
    pub observations: usize,
}

impl std::fmt::Display for ValidationSummary {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "valid: {} providers, {} models, {} offerings, {} surfaces, {} contracts, {} source revisions, {} observations",
            self.providers,
            self.models,
            self.offerings,
            self.surfaces,
            self.contracts,
            self.source_revisions,
            self.observations
        )
    }
}
