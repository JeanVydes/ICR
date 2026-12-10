//! Writing and reading distribution bytes.

use std::path::Path;

use crate::{
    canonical::{CanonicalError, canonical_json},
    publication::PublicationError,
};

pub(crate) fn to_pretty_bytes<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, PublicationError> {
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
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || "dist".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Removes a path if it exists.
pub(crate) fn remove_if_present(path: &Path) -> Result<(), PublicationError> {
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
