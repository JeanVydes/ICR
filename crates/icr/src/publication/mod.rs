//! Deterministic publication of Registry snapshots.
//!
//! A snapshot is a projection of one authoritative Registry revision, never
//! another source of knowledge. Publication is deterministic (the same
//! Registry and generator produce identical bytes) and atomic on disk: every
//! artifact is written into a staging directory, verified by its recorded
//! digest, and only then moved into place. An interrupted publication leaves
//! either the previous distribution or nothing, never a mixture.

use std::path::{Path, PathBuf};

use norte_core::Digest;

use crate::{
    Registry,
    canonical::{CanonicalError, canonical_digest, canonical_json},
    ledger::{
        ArtifactDigest, MAX_ARTIFACT_BYTES, ManifestError, RegistrySchemaVersion, SnapshotArtifact,
        SnapshotManifest, SnapshotManifestInput,
    },
};

/// The generator's version, part of what determines the published bytes.
pub const GENERATOR_VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

/// A generated distribution, held in memory before it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The manifest, excluding itself from the artifacts.
    pub manifest: SnapshotManifest,
    /// The artifacts, including the manifest's own file, in path order.
    pub artifacts: Vec<SnapshotArtifact>,
}

/// Why publication failed.
#[derive(Debug, thiserror::Error)]
pub enum PublicationError {
    /// The Registry has no canonical form.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// The manifest is invalid.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// An artifact could not be written or moved.
    #[error("writing {path}: {source}")]
    Io {
        /// The path involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A staged artifact does not match its recorded digest.
    #[error("{path} does not match its recorded digest")]
    Corrupted {
        /// The artifact path.
        path: String,
    },
    /// The distribution directory exists but is not a directory.
    #[error("{path} is not a directory")]
    NotADirectory {
        /// The path.
        path: PathBuf,
    },
    /// A published Registry artifact fails graph validation.
    #[error("{path} is not a valid Registry: {error}")]
    InvalidRegistry {
        /// The artifact path.
        path: String,
        /// The validation failure.
        error: Box<crate::registry::RegistryError>,
    },
}

/// Generates a snapshot deterministically.
///
/// # Errors
///
/// Returns [`PublicationError`] if the Registry has no canonical form.
pub fn generate(
    registry: &Registry,
    schema_version: RegistrySchemaVersion,
    source_revision: Option<crate::identity::RevisionId>,
) -> Result<Snapshot, PublicationError> {
    let registry_bytes = to_pretty_bytes(registry)?;
    let artifacts = vec![SnapshotArtifact::new("registry.json", registry_bytes)?];
    let input = SnapshotManifestInput {
        schema_version,
        registry,
        source_revision,
        generator_version: GENERATOR_VERSION.to_owned(),
    };
    let manifest = SnapshotManifest::build(&input, &artifacts)?;
    let mut all: Vec<SnapshotArtifact> = artifacts;
    all.push(SnapshotArtifact::new(
        "manifest.json",
        to_pretty_bytes(&manifest)?,
    )?);
    all.sort_by(|left, right| left.path().cmp(right.path()));
    Ok(Snapshot {
        manifest,
        artifacts: all,
    })
}

/// Publishes `snapshot` below `output` atomically.
///
/// The staging directory is a sibling of the destination (same filesystem), so
/// the final rename is atomic. A previous distribution is moved aside and
/// restored if the replacement fails.
///
/// # Errors
///
/// Returns [`PublicationError`] on any I/O failure, or when a staged artifact
/// does not verify against its digest.
pub fn publish(snapshot: &Snapshot, output: &Path) -> Result<(), PublicationError> {
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|source| PublicationError::Io {
        path: parent.to_owned(),
        source,
    })?;
    let staging = parent.join(format!(".{}.staging", name_of(output)));
    let backup = parent.join(format!(".{}.previous", name_of(output)));
    remove_if_present(&staging)?;
    remove_if_present(&backup)?;
    for artifact in &snapshot.artifacts {
        let path = staging.join(artifact.path());
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory).map_err(|source| PublicationError::Io {
                path: directory.to_owned(),
                source,
            })?;
        }
        std::fs::write(&path, artifact.bytes()).map_err(|source| PublicationError::Io {
            path: path.clone(),
            source,
        })?;
        if Digest::of(artifact.bytes())
            != Digest::of(
                &std::fs::read(&path).map_err(|source| PublicationError::Io {
                    path: path.clone(),
                    source,
                })?,
            )
        {
            return Err(PublicationError::Corrupted {
                path: artifact.path().to_owned(),
            });
        }
    }
    if output.exists() {
        if !output.is_dir() {
            return Err(PublicationError::NotADirectory {
                path: output.to_owned(),
            });
        }
        std::fs::rename(output, &backup).map_err(|source| PublicationError::Io {
            path: output.to_owned(),
            source,
        })?;
    }
    match std::fs::rename(&staging, output) {
        Ok(()) => {
            remove_if_present(&backup)?;
            Ok(())
        }
        Err(source) => {
            // Restore the previous distribution before reporting the failure.
            let _ = std::fs::rename(&backup, output);
            Err(PublicationError::Io {
                path: output.to_owned(),
                source,
            })
        }
    }
}

/// Verifies a published distribution against its manifest.
///
/// # Errors
///
/// Returns [`PublicationError`] when an artifact is missing or its bytes do not
/// match the recorded digest.
pub fn verify(output: &Path) -> Result<SnapshotManifest, PublicationError> {
    let manifest_path = output.join("manifest.json");
    let manifest_bytes = std::fs::read(&manifest_path).map_err(|source| PublicationError::Io {
        path: manifest_path.clone(),
        source,
    })?;
    let manifest: SnapshotManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|_| PublicationError::Corrupted {
            path: "manifest.json".to_owned(),
        })?;
    // Structure first: a self-consistent but malformed manifest is still
    // invalid, whatever its digests say.
    manifest.check_structure()?;
    for artifact in &manifest.artifacts {
        let path = output.join(&artifact.path);
        // An artifact path may not leave the distribution through a symlink.
        let resolved = path.canonicalize().map_err(|source| PublicationError::Io {
            path: path.clone(),
            source,
        })?;
        let root = output
            .canonicalize()
            .map_err(|source| PublicationError::Io {
                path: output.to_owned(),
                source,
            })?;
        if !resolved.starts_with(&root) {
            return Err(PublicationError::Corrupted {
                path: artifact.path.clone(),
            });
        }
        let bytes = std::fs::read(&resolved).map_err(|source| PublicationError::Io {
            path: resolved.clone(),
            source,
        })?;
        if bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(PublicationError::Corrupted {
                path: artifact.path.clone(),
            });
        }
        if Digest::of(&bytes) != artifact.digest {
            return Err(PublicationError::Corrupted {
                path: artifact.path.clone(),
            });
        }
        // A semantic check: the Registry artifact must be a valid Registry
        // whose canonical digest is the one the manifest records.
        if artifact.path == "registry.json" {
            let registry: Registry =
                serde_json::from_slice(&bytes).map_err(|_| PublicationError::Corrupted {
                    path: artifact.path.clone(),
                })?;
            // The graph itself must be valid, not merely well typed.
            Registry::validate(
                registry.providers().clone(),
                registry.models().clone(),
                registry.offerings().clone(),
                registry.surfaces().clone(),
                registry.contracts().clone(),
                registry.evidence().clone(),
            )
            .map_err(|error| PublicationError::InvalidRegistry {
                path: artifact.path.clone(),
                error: Box::new(error),
            })?;
            let document = serde_json::to_value(&registry).map_err(|error| {
                PublicationError::Canonical(CanonicalError::Serialize {
                    message: error.to_string(),
                })
            })?;
            if canonical_digest(&document)? != manifest.dataset_digest {
                return Err(PublicationError::Corrupted {
                    path: artifact.path.clone(),
                });
            }
        }
    }
    Ok(manifest)
}

/// The recorded digests of a snapshot's artifacts.
#[must_use]
pub fn artifact_digests(snapshot: &Snapshot) -> Vec<ArtifactDigest> {
    snapshot
        .artifacts
        .iter()
        .map(|artifact| ArtifactDigest {
            path: artifact.path().to_owned(),
            digest: Digest::of(artifact.bytes()),
        })
        .collect()
}

/// Pretty JSON bytes with a trailing newline, in canonical key order.
fn to_pretty_bytes<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, PublicationError> {
    let value = serde_json::to_value(value).map_err(|error| CanonicalError::Serialize {
        message: error.to_string(),
    })?;
    let text = canonical_json(&value)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| CanonicalError::Decode {
            message: error.to_string(),
        })?;
    let mut bytes =
        serde_json::to_vec_pretty(&value).map_err(|error| CanonicalError::Serialize {
            message: error.to_string(),
        })?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// The file name of a path.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || "dist".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Removes a path if it exists.
fn remove_if_present(path: &Path) -> Result<(), PublicationError> {
    if path.is_dir() {
        std::fs::remove_dir_all(path).map_err(|source| PublicationError::Io {
            path: path.to_owned(),
            source,
        })
    } else if path.exists() {
        std::fs::remove_file(path).map_err(|source| PublicationError::Io {
            path: path.to_owned(),
            source,
        })
    } else {
        Ok(())
    }
}
