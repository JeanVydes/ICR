//! Deterministic snapshot generation.
//!
//! A snapshot is a pure projection of a Registry: the same Registry and
//! generator version produce identical bytes, with stable ordering and no
//! wall-clock time, machine path or process identity in any artifact.

use crate::{
    Registry,
    canonical::{CanonicalError, canonical_json},
    ledger::{RegistrySchemaVersion, SnapshotArtifact, SnapshotManifest, SnapshotManifestInput},
};

use super::{PublicationError, Snapshot};

/// The generator's version, part of what determines the published bytes.
pub const GENERATOR_VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

/// The artifact holding the published Registry document.
pub(crate) const REGISTRY_ARTIFACT: &str = "registry.json";

/// The artifact holding the manifest itself.
pub(crate) const MANIFEST_ARTIFACT: &str = "manifest.json";

/// Generates a snapshot deterministically.
///
/// # Errors
///
/// Returns [`PublicationError`] if the Registry has no canonical form or an
/// artifact path is rejected.
pub fn generate(
    registry: &Registry,
    schema_version: RegistrySchemaVersion,
    source_revision: Option<crate::identity::RevisionId>,
) -> Result<Snapshot, PublicationError> {
    generate_with_artifacts(registry, schema_version, source_revision, Vec::new())
}

/// Generates a deterministic Registry snapshot with content-addressed sidecar evidence.
///
/// Additional artifacts are included in the signed-by-digest manifest and are
/// verified with the Registry generation. They do not change the canonical
/// Registry dataset digest.
///
/// # Errors
/// Returns [`PublicationError`] for invalid/duplicate artifacts, unsafe paths,
/// an oversized artifact set or a Registry without a canonical form.
pub fn generate_with_artifacts(
    registry: &Registry,
    schema_version: RegistrySchemaVersion,
    source_revision: Option<crate::identity::RevisionId>,
    additional: impl IntoIterator<Item = (String, Vec<u8>)>,
) -> Result<Snapshot, PublicationError> {
    let registry_bytes = to_pretty_bytes(registry)?;
    let mut artifacts = vec![SnapshotArtifact::new(REGISTRY_ARTIFACT, registry_bytes)?];
    for (path, bytes) in additional {
        if artifacts.len() >= super::MAX_ARTIFACTS {
            return Err(PublicationError::TooManyArtifacts {
                count: artifacts.len().saturating_add(1),
                limit: super::MAX_ARTIFACTS,
            });
        }
        artifacts.push(SnapshotArtifact::new(path, bytes)?);
    }
    let total = artifacts.iter().try_fold(0_u64, |total, artifact| {
        total.checked_add(u64::try_from(artifact.bytes().len()).ok()?)
    });
    if total.is_none_or(|size| size > super::MAX_DISTRIBUTION_BYTES) {
        return Err(PublicationError::DistributionTooLarge {
            limit: super::MAX_DISTRIBUTION_BYTES,
        });
    }
    let input = SnapshotManifestInput {
        schema_version,
        registry,
        source_revision,
        generator_version: GENERATOR_VERSION.to_owned(),
    };
    let manifest = SnapshotManifest::build(&input, &artifacts)?;
    let mut all: Vec<SnapshotArtifact> = artifacts;
    all.push(SnapshotArtifact::new(
        MANIFEST_ARTIFACT,
        to_pretty_bytes(&manifest)?,
    )?);
    all.sort_by(|left, right| left.path().cmp(right.path()));
    Ok(Snapshot {
        manifest,
        artifacts: all,
    })
}

/// Pretty JSON bytes with a trailing newline, in canonical key order.
pub(crate) fn to_pretty_bytes<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, PublicationError> {
    let encode = |_| PublicationError::Canonical(CanonicalError::TooDeep { limit: 0 });
    let value = serde_json::to_value(value).map_err(encode)?;
    let text = canonical_json(&value)?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(encode)?;
    let mut bytes = serde_json::to_vec_pretty(&value).map_err(encode)?;
    bytes.push(b'\n');
    Ok(bytes)
}
