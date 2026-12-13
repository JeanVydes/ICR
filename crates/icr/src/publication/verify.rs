//! Checking a generated snapshot before consuming it.
//!
//! Verification answers one question: *is this distribution internally
//! consistent with what its manifest claims?* It checks the manifest's format
//! and schema versions, that the required artifacts are listed exactly once,
//! that every path stays inside the distribution and names a regular file of
//! bounded size, that every artifact matches its digest, that the snapshot
//! Registry is a valid Registry graph, and that the manifest's dataset digest is
//! the canonical digest of that Registry.
//!
//! Every input is bounded while it is read, not after: the manifest, the
//! artifact count and the aggregate bytes all have limits, and each artifact is
//! digested as it streams. Only the Registry bytes are retained for parsing.
//! Only the Registry's bytes are retained, because they are parsed again.
//!
//! It does **not** establish authenticity. A manifest carries no signature and
//! no publisher identity, so a snapshot that someone else produced
//! consistently verifies just as well: integrity is not authenticity. Who
//! produced a snapshot is a separate guarantee, deliberately out of scope until
//! a signing and trust decision exists.

use std::path::{Path, PathBuf};

use crate::{
    Registry,
    canonical::canonical_digest,
    ledger::{RegistrySchemaVersion, SnapshotManifest},
    registry::{RegistryError, parse_unique},
};

use super::{
    PublicationError,
    artifact::{read_artifact, read_bounded},
    generate::{MANIFEST_ARTIFACT, REGISTRY_ARTIFACT},
};

/// The largest artifact accepted, in bytes.
///
/// It bounds what verifying a distribution reads, so an untrusted manifest
/// cannot make it allocate unbounded memory.
pub const MAX_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;

/// The largest manifest accepted, in bytes.
pub const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;

/// The largest number of artifacts one manifest may list.
pub const MAX_ARTIFACTS: usize = 4096;

/// The largest aggregate size of all listed artifacts, in bytes.
///
/// Individual artifacts are bounded too, but many individually allowed
/// artifacts would still exhaust memory if the total were not.
pub const MAX_DISTRIBUTION_BYTES: u64 = 512 * 1024 * 1024;

/// Verifies the snapshot directory at `output` and returns its manifest.
///
/// The snapshot directory is read as supplied. Coordination between concurrent
/// publishers and readers is the responsibility of distribution infrastructure.
///
/// # Errors
///
/// Returns [`PublicationError`] when the manifest is missing or malformed, its
/// format or schema version is unsupported, a required artifact is missing or
/// listed twice, a path escapes the directory or is not a bounded regular file,
/// an artifact does not match its digest, the Registry is invalid, or the
/// dataset digest does not match.
pub fn verify(output: &Path) -> Result<SnapshotManifest, PublicationError> {
    let manifest_path = output.join(MANIFEST_ARTIFACT);
    let manifest_root = std::fs::canonicalize(output).map_err(|source| PublicationError::Io {
        path: output.to_owned(),
        source,
    })?;
    let resolved_manifest =
        std::fs::canonicalize(&manifest_path).map_err(|source| PublicationError::Io {
            path: manifest_path.clone(),
            source,
        })?;
    if !resolved_manifest.starts_with(&manifest_root) {
        return Err(PublicationError::OutsideDirectory {
            path: MANIFEST_ARTIFACT.to_owned(),
        });
    }
    let manifest_bytes = read_bounded(&resolved_manifest, MAX_MANIFEST_BYTES)?;
    let manifest: SnapshotManifest =
        parse_unique(&manifest_bytes, Path::new(MANIFEST_ARTIFACT)).map_err(manifest_error)?;
    check_versions(&manifest)?;
    let mut registry_bytes: Option<Vec<u8>> = None;
    check_artifacts(&manifest, output, &mut registry_bytes)?;
    let registry_bytes = registry_bytes.ok_or_else(|| PublicationError::MissingArtifact {
        path: REGISTRY_ARTIFACT.to_owned(),
    })?;
    check_registry(&registry_bytes, &manifest)?;
    Ok(manifest)
}

/// Maps a Registry parsing error onto a publication error.
fn manifest_error(error: RegistryError) -> PublicationError {
    match error {
        RegistryError::Malformed { source, .. } => PublicationError::Io {
            path: PathBuf::from(MANIFEST_ARTIFACT),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, source),
        },
        other => PublicationError::Registry(other),
    }
}

/// Checks the manifest's format and schema versions.
fn check_versions(manifest: &SnapshotManifest) -> Result<(), PublicationError> {
    if manifest.manifest_version != crate::ledger::MANIFEST_VERSION {
        return Err(PublicationError::UnsupportedManifestVersion {
            version: manifest.manifest_version.clone(),
        });
    }
    if manifest.schema_version.as_str() != RegistrySchemaVersion::CURRENT {
        return Err(PublicationError::UnsupportedSchemaVersion {
            version: manifest.schema_version.as_str().to_owned(),
        });
    }
    Ok(())
}

/// Checks every listed artifact, and that the required ones are listed.
///
/// `manifest.json` is required at the root of the distribution and is read
/// directly: it cannot list itself, because a manifest never contains its own
/// digest. `registry.json` is required to be listed with a matching digest; its
/// bytes are kept in `registry_bytes`, while every other artifact is only
/// streamed through its digest.
fn check_artifacts(
    manifest: &SnapshotManifest,
    directory: &Path,
    registry_bytes: &mut Option<Vec<u8>>,
) -> Result<(), PublicationError> {
    if manifest.artifacts.len() > MAX_ARTIFACTS {
        return Err(PublicationError::TooManyArtifacts {
            count: manifest.artifacts.len(),
            limit: MAX_ARTIFACTS,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut total: u64 = 0;
    for artifact in &manifest.artifacts {
        if !seen.insert(artifact.path.as_str()) {
            return Err(PublicationError::DuplicateArtifact {
                path: artifact.path.clone(),
            });
        }
        let digest = read_artifact(directory, &artifact.path, &mut total)?;
        if digest != artifact.digest {
            return Err(PublicationError::Corrupted {
                path: artifact.path.clone(),
            });
        }
        if artifact.path == REGISTRY_ARTIFACT {
            *registry_bytes = Some(read_bounded(
                &directory.join(REGISTRY_ARTIFACT),
                MAX_ARTIFACT_BYTES,
            )?);
        }
    }
    if !seen.contains(REGISTRY_ARTIFACT) {
        return Err(PublicationError::MissingArtifact {
            path: REGISTRY_ARTIFACT.to_owned(),
        });
    }
    Ok(())
}

/// Parses the published Registry, validates it, and checks its digest.
fn check_registry(bytes: &[u8], manifest: &SnapshotManifest) -> Result<(), PublicationError> {
    let registry: Registry = parse_unique(bytes, Path::new(REGISTRY_ARTIFACT))?;
    crate::Registry::validate(
        registry.providers().clone(),
        registry.models().clone(),
        registry.offerings().clone(),
        registry.surfaces().clone(),
        registry.contracts().clone(),
        registry.evidence().clone(),
    )?;
    let document = serde_json::to_value(&registry).map_err(|_| {
        PublicationError::Canonical(crate::canonical::CanonicalError::TooDeep { limit: 0 })
    })?;
    let computed = canonical_digest(&document)?;
    if computed != manifest.dataset_digest {
        return Err(PublicationError::DatasetDigestMismatch {
            recorded: manifest.dataset_digest.to_hex(),
            computed: computed.to_hex(),
        });
    }
    Ok(())
}
