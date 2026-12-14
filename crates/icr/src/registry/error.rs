//! Why a dataset could not be loaded or validated.

use std::path::PathBuf;

use thiserror::Error;

use crate::identity::{ObservationId, OfferingId, SourceRevisionId, SurfaceId};

/// Why a dataset could not be loaded or validated.
#[derive(Debug, Error)]
pub enum RegistryError {
    /// The operation has a malformed, conflicting, or misplaced fact.
    #[error("invalid operation fact {0}")]
    InvalidOperationFact(String),
    /// A record could not be read.
    #[error("reading {path}: {source}")]
    Io {
        /// The record path.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A record was larger than the accepted bound.
    #[error("{path} is larger than {limit} bytes")]
    RecordTooLarge {
        /// The record path.
        path: PathBuf,
        /// The accepted bound.
        limit: u64,
    },
    /// A record was not valid JSON, or did not match its type.
    #[error("parsing {path}: {source}")]
    Malformed {
        /// The record path.
        path: PathBuf,
        /// The parser's error.
        source: serde_json::Error,
    },
    /// A JSON object repeats a key, so its meaning would depend on order.
    #[error("{path} repeats the object key `{key}`")]
    DuplicateKey {
        /// The record path.
        path: PathBuf,
        /// The repeated key.
        key: String,
    },
    /// The dataset declares an unknown format.
    #[error("unsupported dataset format: {format}")]
    UnsupportedFormat {
        /// The declared format.
        format: String,
    },
    /// The dataset declares an unknown schema version.
    #[error("unsupported schema version: {version}")]
    UnsupportedSchemaVersion {
        /// The declared version.
        version: String,
    },
    /// A record's identity field disagrees with its file location.
    #[error("{path} declares a different identity: {declared}")]
    KeyMismatch {
        /// The record location.
        path: String,
        /// The identity the record declares.
        declared: String,
    },
    /// A record references something the dataset does not contain.
    #[error("{from} references missing {to}")]
    MissingReference {
        /// The referring record.
        from: String,
        /// The absent target.
        to: String,
    },
    /// An offering binds a surface that belongs to another provider.
    #[error(
        "offering {offering} binds surface {surface} of another provider ({offering_provider} vs {surface_provider})"
    )]
    ProviderMismatch {
        /// The offering.
        offering: OfferingId,
        /// The surface.
        surface: SurfaceId,
        /// The offering's provider.
        offering_provider: String,
        /// The surface's provider.
        surface_provider: String,
    },
    /// An offering binds the same surface twice.
    #[error("offering {offering} binds surface {surface} more than once")]
    DuplicateBinding {
        /// The offering.
        offering: OfferingId,
        /// The repeated surface.
        surface: SurfaceId,
    },
    /// Two records declare the same identity.
    #[error("duplicate identity in {path}")]
    DuplicateIdentity {
        /// The later record.
        path: String,
    },
    /// An offering binds no surface, so nothing can resolve it.
    #[error("offering {offering} binds no surface")]
    UnboundOffering {
        /// The offering.
        offering: OfferingId,
    },
    /// A record names an evidence source or observation the dataset lacks.
    #[error("{from} references missing evidence {to}")]
    MissingEvidence {
        /// The referring record.
        from: String,
        /// The absent evidence.
        to: String,
    },
    /// A source revision names a source the dataset lacks.
    #[error("source revision {revision} references missing source {source_id}")]
    MissingSource {
        /// The revision.
        revision: SourceRevisionId,
        /// The absent source, as written.
        source_id: String,
    },
    /// A contract asserts incompatible payloads of one quirk category.
    #[error("contract {contract} has incompatible quirks: {detail}")]
    IncompatibleQuirks {
        /// The contract.
        contract: crate::identity::ContractId,
        /// The conflict.
        detail: String,
    },
    /// An observation assertion has an empty identifier.
    #[error("observation {observation} has an assertion with an empty identifier")]
    EmptyAssertion {
        /// The observation.
        observation: ObservationId,
    },
    /// An evidence index key disagrees with the record's own identity.
    #[error("evidence record {path} declares a different identity: {declared}")]
    EvidenceKeyMismatch {
        /// The record location.
        path: String,
        /// The identity the record declares.
        declared: String,
    },
    /// An offering binds a surface while referencing a contract for another.
    #[error(
        "offering {offering} binds surface {binding_surface} but contract {contract} describes surface {contract_surface}"
    )]
    ContractSurfaceMismatch {
        /// The offering.
        offering: OfferingId,
        /// The surface the binding selects.
        binding_surface: SurfaceId,
        /// The referenced contract.
        contract: crate::identity::ContractId,
        /// The surface the contract describes.
        contract_surface: SurfaceId,
    },
    /// A contract speaks a wire family the surface it describes does not.
    #[error(
        "contract {contract} describes wire {contract_wire} on surface {surface}, which speaks {surface_wire}"
    )]
    WireFamilyMismatch {
        /// The contract.
        contract: crate::identity::ContractId,
        /// The surface it describes.
        surface: SurfaceId,
        /// The contract's wire family.
        contract_wire: String,
        /// The surface's wire family.
        surface_wire: String,
    },
    /// One observation records the same assertion identifier twice.
    #[error("observation {observation} records assertion `{assertion}` more than once")]
    DuplicateAssertion {
        /// The observation.
        observation: ObservationId,
        /// The repeated assertion identifier.
        assertion: String,
    },
    /// A claim cites an assertion that did not pass as if it supported it.
    #[error("{from} cites {to} as support, but its outcome was {outcome}")]
    UnsupportedEvidence {
        /// The referring record.
        from: String,
        /// The evidence reference.
        to: String,
        /// The recorded outcome.
        outcome: String,
    },
    /// A passing observation is for a different provider, model, or API
    /// surface than the contract or offering that cites it.
    #[error(
        "{from} cites observation {observation} with scope {actual}, expected one of {expected:?}"
    )]
    EvidenceScopeMismatch {
        /// The claim that cites the observation.
        from: String,
        /// The observation whose scope differs.
        observation: ObservationId,
        /// The applicable scope or scopes for the claim.
        expected: Vec<String>,
        /// The scope recorded by the observation.
        actual: String,
    },
    /// An observation names a provider or surface the dataset lacks.
    #[error("observation {observation} targets missing {to}")]
    MissingObservationTarget {
        /// The observation.
        observation: ObservationId,
        /// The absent target.
        to: String,
    },
    /// A contract's exposed operations disagree with the ones its wire describes.
    #[error(
        "contract {contract} lists operations its wire does not describe ({exposed_only:?}) or describes operations it does not list ({described_only:?})"
    )]
    OperationMismatch {
        /// The contract.
        contract: crate::identity::ContractId,
        /// Operations it lists but does not describe.
        exposed_only: Vec<String>,
        /// Operations it describes but does not list.
        described_only: Vec<String>,
    },
    /// A contract repeats an operation in its exposed or wire descriptions.
    #[error("contract {contract} describes operation `{operation}` more than once in {collection}")]
    DuplicateOperation {
        /// The contract.
        contract: crate::identity::ContractId,
        /// The repeated operation.
        operation: String,
        /// The collection containing the duplicate (`operations` or `wire.operations`).
        collection: &'static str,
    },
}
