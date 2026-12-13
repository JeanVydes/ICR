//! Reading a bounded dataset from disk.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{
    evidence::EvidenceIndex,
    registry::{ApiSurface, Contract, ModelRecord, Offering, Provider, Registry, RegistryError},
};

/// The largest dataset file accepted, in bytes.
const MAX_RECORD_BYTES: u64 = 4 * 1024 * 1024;

/// The committed manifest, which declares structure and never its own Git SHA.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetManifest {
    /// The canonical record schema version.
    pub schema_version: String,
    /// The dataset format name.
    pub format: String,
}

/// Loads and validates the dataset rooted at `path`.
pub(super) fn load(path: &Path) -> Result<Registry, RegistryError> {
    let manifest = read_json::<DatasetManifest>(&path.join("manifest.json"))?;
    if manifest.format != "icr" {
        return Err(RegistryError::UnsupportedFormat {
            format: manifest.format,
        });
    }
    if manifest.schema_version != "0.1.0" {
        return Err(RegistryError::UnsupportedSchemaVersion {
            version: manifest.schema_version,
        });
    }

    let providers = collect(&path.join("providers"), |record: &Provider| {
        record.id.clone()
    })?;
    let models = collect(&path.join("models"), |record: &ModelRecord| {
        record.key.clone()
    })?;
    let offerings = collect(&path.join("offerings"), |record: &Offering| {
        record.id.clone()
    })?;
    let surfaces = collect(&path.join("surfaces"), |record: &ApiSurface| {
        record.id.clone()
    })?;
    let contracts = collect(&path.join("contracts"), |record: &Contract| {
        record.id.clone()
    })?;
    let evidence_path = path.join("evidence.json");
    let evidence = if evidence_path.exists() {
        read_json::<EvidenceIndex>(&evidence_path)?
    } else {
        EvidenceIndex::default()
    };

    Registry::validate(providers, models, offerings, surfaces, contracts, evidence)
}

/// Reads one bounded JSON record.
///
/// # Errors
///
/// Returns [`RegistryError::Io`] when the record cannot be read,
/// [`RegistryError::RecordTooLarge`] when it exceeds the accepted bound,
/// [`RegistryError::DuplicateKey`] when an object repeats a key, and
/// [`RegistryError::Malformed`] when it is not valid JSON of type `T`.
pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, RegistryError> {
    let metadata = std::fs::metadata(path).map_err(|source| RegistryError::Io {
        path: path.to_owned(),
        source,
    })?;
    if metadata.len() > MAX_RECORD_BYTES {
        return Err(RegistryError::RecordTooLarge {
            path: path.to_owned(),
            limit: MAX_RECORD_BYTES,
        });
    }
    let bytes = std::fs::read(path).map_err(|source| RegistryError::Io {
        path: path.to_owned(),
        source,
    })?;
    crate::registry::parse_unique(&bytes, path)
}

/// Reads every `*.json` record under `directory`, keyed by its identity field.
fn collect<T, K>(directory: &Path, key: impl Fn(&T) -> K) -> Result<BTreeMap<K, T>, RegistryError>
where
    T: for<'de> Deserialize<'de>,
    K: Ord,
{
    let mut records = BTreeMap::new();
    if !directory.exists() {
        return Ok(records);
    }
    let mut paths = Vec::new();
    collect_paths(directory, &mut paths)?;
    paths.sort();
    for path in paths {
        let record: T = read_json(&path)?;
        if records.insert(key(&record), record).is_some() {
            return Err(RegistryError::DuplicateIdentity {
                path: path.display().to_string(),
            });
        }
    }
    Ok(records)
}

/// The record paths under `directory`, in a stable order.
fn collect_paths(directory: &Path, paths: &mut Vec<PathBuf>) -> Result<(), RegistryError> {
    let entries = std::fs::read_dir(directory).map_err(|source| RegistryError::Io {
        path: directory.to_owned(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| RegistryError::Io {
            path: directory.to_owned(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect_paths(&path, paths)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            paths.push(path);
        }
    }
    Ok(())
}
