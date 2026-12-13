//! Bounded reading of snapshot artifacts.
//!
//! Artifact bytes are read once through the same bounded file reader used for
//! the manifest. The digest and parsed Registry both use those returned bytes.

use std::{io::Read as _, path::Path};

use norte::Digest;

use super::{
    PublicationError,
    verify::{MAX_ARTIFACT_BYTES, MAX_DISTRIBUTION_BYTES},
};

/// Reads one artifact, refusing anything outside the directory or unbounded,
/// and accounting its actual bytes against the distribution total.
pub(super) fn read_artifact(
    directory: &Path,
    path: &str,
    total: &mut u64,
) -> Result<(Digest, Vec<u8>), PublicationError> {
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
    let full = directory.join(relative);
    // The path as it resolves must stay inside the snapshot directory: a
    // symlink to elsewhere is rejected rather than followed, even if its
    // content would digest correctly.
    let resolved = std::fs::canonicalize(&full).map_err(|source| PublicationError::Io {
        path: full.clone(),
        source,
    })?;
    let root = std::fs::canonicalize(directory).map_err(|source| PublicationError::Io {
        path: directory.to_owned(),
        source,
    })?;
    if !resolved.starts_with(&root) {
        return Err(PublicationError::OutsideDirectory {
            path: path.to_owned(),
        });
    }
    let bytes = read_bounded(&resolved, path, MAX_ARTIFACT_BYTES, Some(total))?;
    Ok((Digest::of(&bytes), bytes))
}

/// Reads at most `limit` bytes from a regular file and accounts the bytes read
/// against the optional aggregate snapshot bound.
pub(super) fn read_bounded(
    path: &Path,
    label: &str,
    limit: u64,
    total: Option<&mut u64>,
) -> Result<Vec<u8>, PublicationError> {
    let metadata = std::fs::metadata(path).map_err(|source| PublicationError::Io {
        path: path.to_owned(),
        source,
    })?;
    if !metadata.is_file() {
        return Err(PublicationError::NotAFile {
            path: label.to_owned(),
        });
    }
    let file = std::fs::File::open(path).map_err(|source| PublicationError::Io {
        path: path.to_owned(),
        source,
    })?;
    let opened_metadata = file.metadata().map_err(|source| PublicationError::Io {
        path: path.to_owned(),
        source,
    })?;
    if !opened_metadata.is_file() {
        return Err(PublicationError::NotAFile {
            path: label.to_owned(),
        });
    }
    read_bounded_reader(file, path, label, limit, total)
}

fn read_bounded_reader(
    reader: impl std::io::Read,
    path: &Path,
    label: &str,
    limit: u64,
    total: Option<&mut u64>,
) -> Result<Vec<u8>, PublicationError> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| PublicationError::Io {
            path: path.to_owned(),
            source,
        })?;
    if bytes.len() as u64 > limit {
        return Err(PublicationError::ArtifactTooLarge {
            path: label.to_owned(),
            limit,
        });
    }
    if let Some(total) = total {
        let next = (*total).saturating_add(bytes.len() as u64);
        if next > MAX_DISTRIBUTION_BYTES {
            return Err(PublicationError::DistributionTooLarge {
                limit: MAX_DISTRIBUTION_BYTES,
            });
        }
        *total = next;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        reason = "these focused tests use fixed in-memory readers"
    )]

    use std::io::Cursor;

    use super::*;

    #[test]
    fn aggregate_size_uses_bytes_returned_by_the_reader() {
        let payload = b"bytes returned by the reader";
        let mut total = 7;
        let bytes = read_bounded_reader(
            Cursor::new(payload),
            Path::new("artifact.json"),
            "artifact.json",
            MAX_ARTIFACT_BYTES,
            Some(&mut total),
        )
        .expect("reads bounded bytes");

        assert_eq!(bytes, payload);
        assert_eq!(Digest::of(&bytes), Digest::of(payload));
        assert_eq!(total, 7 + payload.len() as u64);
    }

    #[test]
    fn artifact_digest_is_for_the_same_bytes_returned_for_parsing() {
        let payload = br#"{"providers":{}}"#;
        let bytes = read_bounded_reader(
            Cursor::new(payload),
            Path::new("registry.json"),
            "registry.json",
            MAX_ARTIFACT_BYTES,
            None,
        )
        .expect("reads Registry bytes once");
        let digest = Digest::of(&bytes);
        let parsed: serde_json::Value =
            serde_json::from_slice(&bytes).expect("parses the verified bytes");

        assert_eq!(bytes, payload);
        assert_eq!(parsed, serde_json::json!({"providers": {}}));
        assert_eq!(digest, Digest::of(payload));
    }

    #[test]
    fn aggregate_bound_rejects_bytes_returned_even_without_file_metadata() {
        let payload = b"actual bytes";
        let mut total = MAX_DISTRIBUTION_BYTES - payload.len() as u64 + 1;
        let result = read_bounded_reader(
            Cursor::new(payload),
            Path::new("artifact.json"),
            "artifact.json",
            MAX_ARTIFACT_BYTES,
            Some(&mut total),
        );

        assert!(matches!(
            result,
            Err(PublicationError::DistributionTooLarge { .. })
        ));
        assert_eq!(total, MAX_DISTRIBUTION_BYTES - payload.len() as u64 + 1);
    }
}
