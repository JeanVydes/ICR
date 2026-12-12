use std::{path::Path, process::Command};

use icr::{Registry, identity::CandidateId};
use serde::Serialize;

use super::CliError;
mod artifact;
mod git;
mod snapshot;
pub(super) use artifact::{
    check_candidate_artifact, materialize_candidate_evidence, parse_candidate, persist_candidate,
};
use git::{
    ensure_success, git, git_text, remote_ref, reserve_worktree_path, validate_relative_path,
};
pub(super) use snapshot::publish_reviewed_snapshot;

pub(super) fn push_candidate(
    repository: &Path,
    github_repository: &str,
    registry_dir: &Path,
    remote: &str,
    base_branch: &str,
    candidate: &CandidateId,
) -> Result<String, CliError> {
    validate_relative_path(registry_dir)?;
    if remote.is_empty()
        || remote.starts_with('-')
        || !remote
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        return Err(argument("invalid Git remote name"));
    }
    git(
        repository,
        [
            "check-ref-format".to_owned(),
            format!("refs/heads/{base_branch}"),
        ],
    )?;
    let base_ref = format!("refs/heads/{base_branch}");
    let remote_base = remote_ref(repository, remote, &base_ref)?
        .ok_or_else(|| argument("target branch does not exist on the configured remote"))?;
    if remote_base != candidate.base.to_string() {
        return Err(argument(
            "remote target branch no longer matches the candidate base revision",
        ));
    }

    let (worktree, reservation) = reserve_worktree_path()?;
    let added = git(
        repository,
        [
            "worktree".to_owned(),
            "add".to_owned(),
            "--detach".to_owned(),
            worktree.display().to_string(),
            candidate.base.to_string(),
        ],
    );
    if let Err(error) = added {
        let _ = std::fs::remove_file(reservation);
        return Err(error);
    }

    let result = build_and_push(
        repository,
        &worktree,
        github_repository,
        registry_dir,
        remote,
        candidate,
        &remote_base,
    );
    let cleanup = git(
        repository,
        [
            "worktree".to_owned(),
            "remove".to_owned(),
            "--force".to_owned(),
            worktree.display().to_string(),
        ],
    );
    let _ = std::fs::remove_file(reservation);
    match (result, cleanup) {
        (Ok(commit), Ok(_)) => Ok(commit),
        (Err(error), _) => Err(error),
        (Ok(_), Err(_)) => Err(argument("could not clean up candidate worktree")),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "branch construction commits and atomically verifies one candidate publication"
)]
fn build_and_push(
    repository: &Path,
    worktree: &Path,
    github_repository: &str,
    registry_dir: &Path,
    remote: &str,
    candidate: &CandidateId,
    base_sha: &str,
) -> Result<String, CliError> {
    let artifact = repository
        .join(".icr")
        .join("candidates")
        .join(format!("{}.json", candidate.digest));
    let registry: Registry = serde_json::from_slice(
        &std::fs::read(&artifact).map_err(|_| argument("candidate artifact is unavailable"))?,
    )?;
    let output_registry = worktree.join(registry_dir);
    let source_manifest = output_registry.join("manifest.json");
    let manifest = std::fs::read(source_manifest)
        .map_err(|_| argument("could not read base Registry manifest"))?;
    if output_registry.exists() {
        std::fs::remove_dir_all(&output_registry)
            .map_err(|_| argument("could not replace candidate Registry directory"))?;
    }
    std::fs::create_dir_all(&output_registry)
        .map_err(|_| argument("could not create candidate Registry directory"))?;
    std::fs::write(output_registry.join("manifest.json"), manifest)
        .map_err(|_| argument("could not write candidate Registry manifest"))?;
    write_records(
        &output_registry.join("providers"),
        registry.providers().values(),
    )?;
    write_records(&output_registry.join("models"), registry.models().values())?;
    write_records(
        &output_registry.join("offerings"),
        registry.offerings().values(),
    )?;
    write_records(
        &output_registry.join("surfaces"),
        registry.surfaces().values(),
    )?;
    write_records(
        &output_registry.join("contracts"),
        registry.contracts().values(),
    )?;
    std::fs::write(
        output_registry.join("evidence.json"),
        serde_json::to_vec_pretty(registry.evidence())?,
    )
    .map_err(|_| argument("could not write candidate evidence index"))?;

    materialize_candidate_evidence(repository, candidate, &output_registry)?;

    git(
        worktree,
        [
            "add".to_owned(),
            "--".to_owned(),
            registry_dir.display().to_string(),
        ],
    )?;
    let tree = git_text(worktree, ["write-tree".to_owned()])?;
    let timestamp = git_text(
        repository,
        [
            "show".to_owned(),
            "-s".to_owned(),
            "--format=%ct".to_owned(),
            candidate.base.to_string(),
        ],
    )?;
    let date = format!("@{} +0000", timestamp.trim());
    let commit = Command::new("git")
        .current_dir(worktree)
        .args([
            "commit-tree",
            tree.trim(),
            "-p",
            &candidate.base.to_string(),
            "-m",
        ])
        .arg(format!("ICR candidate {}", candidate.digest))
        .env("GIT_AUTHOR_NAME", "ICR Candidate")
        .env("GIT_AUTHOR_EMAIL", "icr-candidate@invalid")
        .env("GIT_COMMITTER_NAME", "ICR Candidate")
        .env("GIT_COMMITTER_EMAIL", "icr-candidate@invalid")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .map_err(|_| argument("could not create candidate commit"))?;
    ensure_success(&commit, "could not create candidate commit")?;
    let commit = String::from_utf8_lossy(&commit.stdout).trim().to_owned();
    if commit.len() != 40 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(argument("Git returned an invalid candidate commit"));
    }
    let branch = format!("icr/candidate-{}", candidate.digest);
    let branch_ref = format!("refs/heads/{branch}");
    let branch_commit = if let Some(existing) = remote_ref(repository, remote, &branch_ref)? {
        if existing != commit {
            return Err(argument(
                "candidate branch already points to another commit",
            ));
        }
        existing
    } else {
        let push = git(
            repository,
            [
                "push".to_owned(),
                remote.to_owned(),
                format!("{commit}:{branch_ref}"),
            ],
        );
        if push.is_err() && remote_ref(repository, remote, &branch_ref)?.as_deref() != Some(&commit)
        {
            return Err(argument(
                "candidate branch push failed; check configured Git credentials and remote access",
            ));
        }
        let pushed = remote_ref(repository, remote, &branch_ref)?
            .ok_or_else(|| argument("remote candidate branch was not created"))?;
        if pushed != commit {
            return Err(argument(
                "remote candidate branch does not match the candidate commit",
            ));
        }
        pushed
    };
    let store = icr::maintenance::SqliteTaskStore::open(repository.join(".icr/operations.sqlite"))
        .map_err(|error| argument_owned(format!("could not open operation state: {error}")))?;
    let admission = store
        .admit_candidate_ref(
            github_repository,
            &branch,
            &branch_commit,
            base_sha,
            &candidate.base,
            &candidate.digest.to_hex(),
        )
        .map_err(|error| argument_owned(format!("could not bind candidate commit: {error}")))?;
    if admission == icr::maintenance::DeliveryAdmission::Conflict {
        return Err(argument(
            "candidate branch identity is already bound to different content",
        ));
    }
    check_candidate_artifact(&repository.join(".icr"), candidate)?;
    Ok(branch)
}

fn write_records<'a, T: Serialize + 'a>(
    directory: &Path,
    values: impl Iterator<Item = &'a T>,
) -> Result<(), CliError> {
    std::fs::create_dir_all(directory)
        .map_err(|_| argument("could not create Registry record directory"))?;
    for (index, value) in values.enumerate() {
        let file = directory.join(format!("{index:08}.json"));
        std::fs::write(file, serde_json::to_vec_pretty(value)?)
            .map_err(|_| argument("could not write Registry record"))?;
    }
    Ok(())
}

fn argument(message: &'static str) -> CliError {
    CliError::Argument(message.to_owned())
}

fn argument_owned(message: String) -> CliError {
    CliError::Argument(message)
}

#[cfg(test)]
mod tests;
