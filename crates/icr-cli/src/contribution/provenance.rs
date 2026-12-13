//! Git-backed validation that a loaded Registry is the declared base dataset.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::cli::CliError;
use icr::identity::RevisionId;

use super::git;

/// Confirms that the loaded Registry is exactly the dataset at the declared
/// Git revision. This prevents local edits from being attributed to a base.
pub(crate) fn verify_registry_revision(
    registry: &Path,
    revision: &RevisionId,
) -> Result<PathBuf, CliError> {
    let registry = registry
        .canonicalize()
        .map_err(|error| CliError::Argument(format!("could not resolve Registry path: {error}")))?;
    let repository = PathBuf::from(git(&registry, ["rev-parse", "--show-toplevel"])?);
    let repository = repository
        .canonicalize()
        .map_err(|error| CliError::Argument(format!("could not resolve Git root: {error}")))?;
    if git(&repository, ["rev-parse", "HEAD"])? != revision.to_string() {
        return Err(CliError::Argument(
            "the supplied revision does not match the repository HEAD".to_owned(),
        ));
    }
    let relative = registry.strip_prefix(&repository).map_err(|_| {
        CliError::Argument("the Registry path is outside the Git repository".to_owned())
    })?;
    let relative = relative
        .to_str()
        .ok_or_else(|| CliError::Argument("the Registry path is not valid UTF-8".to_owned()))?;
    let listing = git_bytes(
        &repository,
        &[
            "ls-tree",
            "-r",
            "--name-only",
            "-z",
            &revision.to_string(),
            "--",
            relative,
        ],
    )?;
    let prefix = format!("{}/", relative.trim_end_matches('/'));
    let expected: BTreeSet<String> = listing
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| String::from_utf8_lossy(entry).into_owned())
        .map(|entry| {
            entry
                .strip_prefix(&prefix)
                .map(str::to_owned)
                .ok_or_else(|| {
                    CliError::Argument("Git returned a path outside the Registry".to_owned())
                })
        })
        .collect::<Result<_, _>>()?;
    let actual = registry_files(&registry, &registry)?;
    if actual != expected {
        return Err(CliError::Argument(
            "the Registry files on disk do not match the declared Git revision".to_owned(),
        ));
    }
    let git_registry = relative.replace(std::path::MAIN_SEPARATOR, "/");
    for file in &expected {
        let working_path = registry.join(file);
        let working_bytes = std::fs::read(&working_path).map_err(|error| {
            CliError::Argument(format!("reading {}: {error}", working_path.display()))
        })?;
        let object = format!("{revision}:{git_registry}/{file}");
        let committed_bytes = git_bytes(&repository, &["cat-file", "blob", &object])?;
        if working_bytes != committed_bytes {
            return Err(CliError::Argument(
                "the Registry content on disk does not match the declared Git revision".to_owned(),
            ));
        }
    }
    Ok(repository)
}

fn registry_files(root: &Path, directory: &Path) -> Result<BTreeSet<String>, CliError> {
    let mut files = BTreeSet::new();
    for entry in std::fs::read_dir(directory)
        .map_err(|error| CliError::Argument(format!("reading Registry directory: {error}")))?
    {
        let entry = entry
            .map_err(|error| CliError::Argument(format!("reading Registry entry: {error}")))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|error| CliError::Argument(format!("reading Registry entry type: {error}")))?;
        if kind.is_symlink() {
            return Err(CliError::Argument(
                "the Registry dataset cannot contain symbolic links".to_owned(),
            ));
        }
        if kind.is_dir() {
            files.extend(registry_files(root, &path)?);
        } else if kind.is_file() {
            let relative = path.strip_prefix(root).map_err(|_| {
                CliError::Argument("Registry traversal escaped its root".to_owned())
            })?;
            files.insert(
                relative
                    .to_str()
                    .ok_or_else(|| {
                        CliError::Argument("Registry filename is not valid UTF-8".to_owned())
                    })?
                    .replace(std::path::MAIN_SEPARATOR, "/"),
            );
        } else {
            return Err(CliError::Argument(
                "the Registry dataset contains a non-file entry".to_owned(),
            ));
        }
    }
    Ok(files)
}

fn git_bytes(repository: &Path, arguments: &[&str]) -> Result<Vec<u8>, CliError> {
    let output: Output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(arguments)
        .output()
        .map_err(|error| CliError::Argument(format!("could not run git: {error}")))?;
    if !output.status.success() {
        return Err(CliError::Argument(format!(
            "git failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests;
