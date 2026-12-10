//! Verifying a published distribution.
//!
//! Verification establishes *integrity*: the manifest is structurally valid,
//! every artifact matches its recorded digest, and the Registry artifact is a
//! valid graph whose canonical digest is recorded. It does not establish
//! *authenticity*: that the distribution came from a trusted publisher.

use std::path::Path;

use norte_core::Digest;

use crate::{
    Registry,
    canonical::{CanonicalError, canonical_digest},
    ledger::{MAX_ARTIFACT_BYTES, SnapshotManifest},
    publication::PublicationError,
};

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
