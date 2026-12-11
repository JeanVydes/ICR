//! Bounded reading of published artifacts.
//!
//! Every read is bounded while it happens, not after: an artifact's digest is
//! computed as it streams, and no distribution is ever held in memory at once.

use std::{
    fmt::Write as _,
    io::Read as _,
    path::{Path, PathBuf},
};

use norte_core::Digest;
use sha2::{Digest as _, Sha256};

use super::{
    PublicationError,
    verify::{MAX_ARTIFACT_BYTES, MAX_DISTRIBUTION_BYTES},
};

/// Digests one artifact, refusing anything outside the generation or
/// unbounded, and accounting its bytes against the distribution total.
pub(super) fn read_artifact(
    generation: &Path,
    path: &str,
    total: &mut u64,
) -> Result<Digest, PublicationError> {
    let relative = Path::new(path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(PublicationError::OutsideDirectory {
            path: path.to_owned(),
        });
    }
    let full = generation.join(relative);
    // The path as it resolves must stay inside the pinned generation: a
    // symlink to elsewhere is rejected rather than followed, even if its
    // content would digest correctly.
    let resolved = std::fs::canonicalize(&full).map_err(|source| PublicationError::Io {
        path: full.clone(),
        source,
    })?;
    let root = std::fs::canonicalize(generation).map_err(|source| PublicationError::Io {
        path: generation.to_owned(),
        source,
    })?;
    if !resolved.starts_with(&root) {
        return Err(PublicationError::OutsideDirectory {
            path: path.to_owned(),
        });
    }
    let metadata = std::fs::metadata(&resolved).map_err(|source| PublicationError::Io {
        path: full.clone(),
        source,
    })?;
    if !metadata.is_file() {
        return Err(PublicationError::NotAFile {
            path: path.to_owned(),
        });
    }
    if metadata.len() > MAX_ARTIFACT_BYTES {
        return Err(PublicationError::ArtifactTooLarge {
            path: path.to_owned(),
            limit: MAX_ARTIFACT_BYTES,
        });
    }
    *total = total.saturating_add(metadata.len());
    if *total > MAX_DISTRIBUTION_BYTES {
        return Err(PublicationError::DistributionTooLarge {
            limit: MAX_DISTRIBUTION_BYTES,
        });
    }
    let file = std::fs::File::open(&resolved)
        .map_err(|source| PublicationError::Io { path: full, source })?;
    digest_stream(file, path)
}

/// Digests a reader by streaming it, enforcing the artifact bound on the bytes
/// actually read rather than on an earlier metadata size.
fn digest_stream(mut reader: impl std::io::Read, path: &str) -> Result<Digest, PublicationError> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 8 * 1024];
    let mut read: u64 = 0;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|source| PublicationError::Io {
                path: PathBuf::from(path),
                source,
            })?;
        if count == 0 {
            break;
        }
        read = read.saturating_add(count as u64);
        if read > MAX_ARTIFACT_BYTES {
            return Err(PublicationError::ArtifactTooLarge {
                path: path.to_owned(),
                limit: MAX_ARTIFACT_BYTES,
            });
        }
        hasher.update(buffer.get(..count).unwrap_or_default());
    }
    // `Digest` is Norte's content hash, constructed from its hex form because
    // the type does not expose its raw bytes for construction.
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        write!(&mut hex, "{byte:02x}").map_err(|_| PublicationError::Corrupted {
            path: path.to_owned(),
        })?;
    }
    hex.parse().map_err(|_| PublicationError::Corrupted {
        path: path.to_owned(),
    })
}

/// Reads at most `limit` bytes from `path`, failing if it holds more.
pub(super) fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, PublicationError> {
    let file = std::fs::File::open(path).map_err(|source| PublicationError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| PublicationError::Io {
            path: path.to_owned(),
            source,
        })?;
    if bytes.len() as u64 > limit {
        return Err(PublicationError::ArtifactTooLarge {
            path: path.to_string_lossy().into_owned(),
            limit,
        });
    }
    Ok(bytes)
}
