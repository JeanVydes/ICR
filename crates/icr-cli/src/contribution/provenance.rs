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
    let diff = Command::new("git")
        .arg("-C")
        .arg(&repository)
        .args(["diff", "--quiet", &revision.to_string(), "--", relative])
        .output()
        .map_err(|error| CliError::Argument(format!("could not run git: {error}")))?;
    if !diff.status.success() {
        if diff.status.code() == Some(1) {
            return Err(CliError::Argument(
                "the Registry content on disk does not match the declared Git revision".to_owned(),
            ));
        }
        return Err(CliError::Argument(format!(
            "git diff failed: {}",
            String::from_utf8_lossy(&diff.stderr).trim()
        )));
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
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use icr::identity::RevisionId;

    use super::verify_registry_revision;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct TestRepo(PathBuf);

    impl TestRepo {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "icr-registry-provenance-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("registry")).expect("creates test repo");
            run(&root, &["init", "-q"]);
            run(&root, &["config", "user.name", "ICR test"]);
            run(&root, &["config", "user.email", "icr@example.invalid"]);
            fs::write(root.join("registry/manifest.json"), b"{}\n").expect("writes manifest");
            run(&root, &["add", "registry/manifest.json"]);
            run(&root, &["commit", "-qm", "fixture"]);
            Self(root)
        }

        fn revision(&self) -> RevisionId {
            let output = Command::new("git")
                .arg("-C")
                .arg(&self.0)
                .args(["rev-parse", "HEAD"])
                .output()
                .expect("reads revision");
            String::from_utf8(output.stdout)
                .expect("UTF-8 revision")
                .trim()
                .parse()
                .expect("valid revision")
        }
    }

    impl Drop for TestRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run(root: &Path, args: &[&str]) {
        assert!(
            Command::new("git")
                .arg("-C")
                .arg(root)
                .args(args)
                .status()
                .expect("runs Git")
                .success()
        );
    }

    #[test]
    fn rejects_a_modified_tracked_registry_file_for_the_declared_base() {
        let repo = TestRepo::new();
        fs::write(
            repo.0.join("registry/manifest.json"),
            b"{\"edited\":true}\n",
        )
        .expect("edits manifest");
        let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
            .expect_err("must reject content not present at the base revision");
        assert!(
            error
                .to_string()
                .contains("does not match the declared Git revision")
        );
    }

    #[test]
    fn rejects_an_untracked_file_inside_the_registry_dataset() {
        let repo = TestRepo::new();
        fs::write(repo.0.join("registry/extra.json"), b"{}\n").expect("adds extra file");
        let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
            .expect_err("must reject an untracked dataset file");
        assert!(
            error
                .to_string()
                .contains("Registry files on disk do not match")
        );
    }
}
