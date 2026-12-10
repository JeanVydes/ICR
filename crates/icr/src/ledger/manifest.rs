//! The published snapshot manifest.
//!
//! The manifest identifies one published revision: its schema version, the
//! Registry dataset digest, the source Git revision when one is known, and the
//! digest of every artifact. It never contains its own digest, and it contains
//! no wall-clock time or machine path, because those would change the identity
//! of identical content.

use norte_core::Digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    Registry,
    canonical::{CanonicalError, canonical_digest},
    identity::RevisionId,
};

/// The version of the canonical Registry record format.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct RegistrySchemaVersion(String);

impl<'de> Deserialize<'de> for RegistrySchemaVersion {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

impl RegistrySchemaVersion {
    /// The version of the records this build understands.
    pub const CURRENT: &'static str = "0.1.0";

    /// A version from `value`.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError::InvalidVersion`] unless it is a
    /// `major.minor.patch` string of digits.
    pub fn new(value: impl Into<String>) -> Result<Self, ManifestError> {
        let value = value.into();
        let parts: Vec<&str> = value.split('.').collect();
        let valid = parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
        if valid {
            Ok(Self(value))
        } else {
            Err(ManifestError::InvalidVersion { value })
        }
    }

    /// The version as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One published artifact and its content digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArtifactDigest {
    /// The artifact's path within the distribution, always `/`-separated.
    pub path: String,
    /// The SHA-256 of its exact bytes.
    #[schemars(with = "crate::schema::DigestJson")]
    pub digest: Digest,
}

/// The largest accepted artifact, in bytes.
pub const MAX_ARTIFACT_BYTES: usize = 64 * 1024 * 1024;

/// The manifest format this build writes and reads.
pub const MANIFEST_VERSION: &str = "1";

/// One artifact's path and exact bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotArtifact {
    /// The artifact's path within the distribution: relative, `/`-separated,
    /// with no `.` or `..` segment.
    path: String,
    /// Its exact bytes.
    bytes: Vec<u8>,
}

impl SnapshotArtifact {
    /// An artifact at `path` with `bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError::UnsafePath`] when the path is absolute, empty,
    /// or has a `.`/`..`/empty segment, and [`ManifestError::ArtifactTooLarge`]
    /// beyond [`MAX_ARTIFACT_BYTES`].
    pub fn new(path: impl Into<String>, bytes: Vec<u8>) -> Result<Self, ManifestError> {
        let path = path.into();
        if !is_safe_relative_path(&path) {
            return Err(ManifestError::UnsafePath { path });
        }
        if bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(ManifestError::ArtifactTooLarge {
                path,
                size: bytes.len(),
            });
        }
        Ok(Self { path, bytes })
    }

    /// The artifact's relative path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its exact bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Whether `path` is a relative, `/`-separated path that cannot escape its
/// directory.
#[must_use]
pub fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// The inputs of a published manifest.
#[derive(Clone, Debug)]
pub struct SnapshotManifestInput<'a> {
    /// The schema version of the published records.
    pub schema_version: RegistrySchemaVersion,
    /// The Registry the snapshot was generated from.
    pub registry: &'a Registry,
    /// The Git revision it was committed at, when one is known.
    pub source_revision: Option<RevisionId>,
    /// The generator's version, part of what determines the bytes.
    pub generator_version: String,
}

/// A published snapshot's manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapshotManifest {
    /// The manifest format version.
    pub manifest_version: String,
    /// The schema version of the published records.
    pub schema_version: RegistrySchemaVersion,
    /// The generator that produced the artifacts.
    pub generator_version: String,
    /// The Git revision, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_revision: Option<RevisionId>,
    /// The canonical digest of the Registry document.
    #[schemars(with = "crate::schema::DigestJson")]
    pub dataset_digest: Digest,
    /// The published artifacts and their digests.
    pub artifacts: Vec<ArtifactDigest>,
}

impl SnapshotManifest {
    /// The manifest's own canonical digest, which is never stored in it.
    ///
    /// # Errors
    ///
    /// Returns [`CanonicalError`] if the manifest has no canonical form.
    pub fn digest(&self) -> Result<Digest, CanonicalError> {
        canonical_digest(&serde_json::to_value(self).map_err(|error| {
            CanonicalError::Serialize {
                message: error.to_string(),
            }
        })?)
    }

    /// Checks the manifest's structure: format version, schema version,
    /// unique and safe artifact paths, and the presence of the required
    /// artifacts.
    ///
    /// Integrity only: it says the manifest is well formed and consistent with
    /// itself. It does not say who produced it. Authenticity (a signature or a
    /// trusted transport) is a separate guarantee this check does not provide.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError`] describing the first violation.
    pub fn check_structure(&self) -> Result<(), ManifestError> {
        if self.manifest_version != MANIFEST_VERSION {
            return Err(ManifestError::InvalidVersion {
                value: self.manifest_version.clone(),
            });
        }
        if self.schema_version.as_str() != RegistrySchemaVersion::CURRENT {
            return Err(ManifestError::InvalidVersion {
                value: self.schema_version.as_str().to_owned(),
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for artifact in &self.artifacts {
            if !is_safe_relative_path(&artifact.path) {
                return Err(ManifestError::UnsafePath {
                    path: artifact.path.clone(),
                });
            }
            if !seen.insert(artifact.path.as_str()) {
                return Err(ManifestError::DuplicateArtifact {
                    path: artifact.path.clone(),
                });
            }
        }
        // `manifest.json` is the entry point the reader opens first, so it is
        // not an artifact it can list: listing itself would require its own
        // digest inside its own content. The Registry artifact is required.
        if !seen.contains("registry.json") {
            return Err(ManifestError::MissingArtifact {
                path: "registry.json".to_owned(),
            });
        }
        Ok(())
    }

    /// Builds a manifest from a Registry and the exact artifact bytes.
    ///
    /// # Errors
    ///
    /// Returns [`ManifestError`] if the Registry has no canonical form or two
    /// artifacts share a path.
    pub fn build(
        input: &SnapshotManifestInput<'_>,
        artifacts: &[SnapshotArtifact],
    ) -> Result<Self, ManifestError> {
        let document = serde_json::to_value(input.registry).map_err(ManifestError::Serialize)?;
        let dataset_digest = canonical_digest(&document)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut digests = Vec::with_capacity(artifacts.len());
        for artifact in artifacts {
            if !seen.insert(artifact.path.clone()) {
                return Err(ManifestError::DuplicateArtifact {
                    path: artifact.path.clone(),
                });
            }
            digests.push(ArtifactDigest {
                path: artifact.path.clone(),
                digest: Digest::of(&artifact.bytes),
            });
        }
        digests.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Self {
            manifest_version: MANIFEST_VERSION.to_owned(),
            schema_version: input.schema_version.clone(),
            generator_version: input.generator_version.clone(),
            source_revision: input.source_revision.clone(),
            dataset_digest,
            artifacts: digests,
        })
    }
}

/// Why a manifest could not be built.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// A version string is not `major.minor.patch`.
    #[error("invalid version: {value}")]
    InvalidVersion {
        /// The rejected value.
        value: String,
    },
    /// Two artifacts share a path.
    #[error("duplicate artifact path: {path}")]
    DuplicateArtifact {
        /// The repeated path.
        path: String,
    },
    /// An artifact path could escape the distribution directory.
    #[error("unsafe artifact path: {path}")]
    UnsafePath {
        /// The rejected path.
        path: String,
    },
    /// An artifact exceeds the accepted size.
    #[error("artifact {path} is {size} bytes, over the limit")]
    ArtifactTooLarge {
        /// Its path.
        path: String,
        /// Its size.
        size: usize,
    },
    /// A required artifact is absent from the manifest.
    #[error("the manifest does not list the required artifact {path}")]
    MissingArtifact {
        /// The absent path.
        path: String,
    },
    /// A value has no canonical representation.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// A value could not be serialized to JSON.
    #[error("serializing a value: {0}")]
    Serialize(serde_json::Error),
}
