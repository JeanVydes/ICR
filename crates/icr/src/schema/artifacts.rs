//! The committed schema artifacts and their regeneration.
//!
//! Each entry names one public boundary type and the file its generated schema
//! lives at. CI regenerates them and fails when the committed bytes differ, so
//! this table is the single declaration of what is published.

use std::{path::Path, path::PathBuf};

use thiserror::Error;

use crate::{
    contribution::ContributionState,
    evidence::{
        EvidenceIndex, EvidenceRef, EvidenceRefs, ObservationRecord, Source, SourceRevision,
    },
    identity::{
        CandidateId, ContractId, ModelKey, ObservationId, OfferingId, ProbeId, RevisionId,
        SchemaId, SourceId, SourceRevisionId, SurfaceId,
    },
    integration::Proposal,
    knowledge::{Applicability, Knowledge, Lifecycle, ValidityInterval},
    probe::{ProbeOutcome, ProbeSpec},
    records::{
        ApiSurface, Contract, GenerationContract, ModelRecord, Offering, Provider, QuirkAssertion,
        WireContract,
    },
    registry::{DatasetManifest, Registry},
    review::ReviewReport,
};

/// One generated schema artifact.
struct Artifact {
    /// The path below the schema directory.
    file: &'static str,
    /// The generated schema, as pretty-printed JSON.
    document: fn() -> Result<String, SchemaError>,
}

/// Why schema generation or writing failed.
#[derive(Debug, Error)]
pub enum SchemaError {
    /// A generated schema could not be serialized.
    #[error("serializing a generated schema: {0}")]
    Serialize(#[from] serde_json::Error),
    /// An artifact could not be written.
    #[error("writing {path}: {source}")]
    Write {
        /// The artifact path.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
}

/// Renders the root schema of `T` as a pretty-printed JSON document.
fn render<T: schemars::JsonSchema>() -> Result<String, SchemaError> {
    let value = super::schema_value_for::<T>()?;
    Ok(format!("{value:#}\n"))
}

/// The generated artifacts, in stable order.
fn artifacts() -> Vec<Artifact> {
    macro_rules! artifact {
        ($file:literal, $ty:ty) => {
            Artifact {
                file: $file,
                document: || render::<$ty>(),
            }
        };
    }

    vec![
        artifact!("registry/provider.schema.json", Provider),
        artifact!("registry/model.schema.json", ModelRecord),
        artifact!("registry/offering.schema.json", Offering),
        artifact!("registry/surface.schema.json", ApiSurface),
        artifact!("registry/contract.schema.json", Contract),
        artifact!("registry/wire.schema.json", WireContract),
        artifact!("registry/quirk-assertion.schema.json", QuirkAssertion),
        artifact!(
            "registry/generation-contract.schema.json",
            GenerationContract
        ),
        artifact!("registry/applicability.schema.json", Applicability),
        artifact!("registry/validity-interval.schema.json", ValidityInterval),
        artifact!("registry/source.schema.json", Source),
        artifact!("registry/observation.schema.json", ObservationRecord),
        artifact!("registry/evidence.schema.json", EvidenceIndex),
        artifact!("registry/source-revision.schema.json", SourceRevision),
        artifact!("registry/dataset-manifest.schema.json", DatasetManifest),
        artifact!("registry/registry.schema.json", Registry),
        artifact!("registry/evidence-ref.schema.json", EvidenceRef),
        artifact!("registry/evidence-refs.schema.json", EvidenceRefs),
        artifact!("registry/lifecycle.schema.json", Lifecycle),
        artifact!("registry/knowledge-bool.schema.json", Knowledge<bool>),
        artifact!("registry/model-key.schema.json", ModelKey),
        artifact!("registry/offering-id.schema.json", OfferingId),
        artifact!("registry/surface-id.schema.json", SurfaceId),
        artifact!("registry/contract-id.schema.json", ContractId),
        artifact!("registry/source-id.schema.json", SourceId),
        artifact!("registry/source-revision-id.schema.json", SourceRevisionId),
        artifact!("registry/observation-id.schema.json", ObservationId),
        artifact!("registry/probe-id.schema.json", ProbeId),
        artifact!("registry/schema-id.schema.json", SchemaId),
        artifact!("registry/revision-id.schema.json", RevisionId),
        artifact!("registry/candidate-id.schema.json", CandidateId),
        artifact!("registry/proposal.schema.json", Proposal),
        artifact!("registry/review-report.schema.json", ReviewReport),
        artifact!("registry/contribution-state.schema.json", ContributionState),
        artifact!("registry/probe-spec.schema.json", ProbeSpec),
        artifact!("registry/probe-outcome.schema.json", ProbeOutcome),
    ]
}

/// The committed schema documents, by relative path.
///
/// # Errors
///
/// Returns [`SchemaError`] if a schema cannot be rendered.
pub fn committed() -> Result<Vec<(&'static str, String)>, SchemaError> {
    artifacts()
        .into_iter()
        .map(|artifact| Ok((artifact.file, (artifact.document)()?)))
        .collect()
}

/// Writes every schema below `output`, returning the written paths.
///
/// # Errors
///
/// Returns [`SchemaError`] if a schema cannot be rendered or a file cannot be
/// written.
pub fn write_committed(output: &Path) -> Result<Vec<PathBuf>, SchemaError> {
    let mut written = Vec::new();
    for (file, document) in committed()? {
        let path = output.join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| SchemaError::Write {
                path: parent.to_owned(),
                source,
            })?;
        }
        std::fs::write(&path, document).map_err(|source| SchemaError::Write {
            path: path.clone(),
            source,
        })?;
        written.push(path);
    }
    Ok(written)
}
