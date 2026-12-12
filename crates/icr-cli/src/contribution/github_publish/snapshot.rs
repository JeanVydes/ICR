use std::path::Path;

use icr::{Registry, identity::CandidateId};

use super::{
    super::CliError,
    argument, check_candidate_artifact,
    git::{remote_ref, validate_relative_path},
};

const EVIDENCE_BUNDLE_LIMIT: usize = 64 * 1024 * 1024;

mod evidence;
use evidence::{evidence_artifacts, read_evidence_bundle};

/// Publishes a deterministic snapshot only after a current exact-candidate GitHub approval.
#[allow(
    clippy::too_many_arguments,
    reason = "publishing must validate each repository, review, candidate, evidence and output input"
)]
pub(crate) fn publish_reviewed_snapshot(
    root: &Path,
    repository: &str,
    registry_dir: &Path,
    remote: &str,
    base_branch: &str,
    pull_request: u64,
    candidate: &CandidateId,
    evidence_bundle: &Path,
    output: &Path,
) -> Result<Vec<String>, CliError> {
    validate_relative_path(registry_dir)?;
    check_candidate_artifact(&root.join(".icr"), candidate)?;
    let base_sha = remote_ref(root, remote, &format!("refs/heads/{base_branch}"))?
        .ok_or_else(|| argument("candidate base branch is absent from remote"))?;
    if base_sha != candidate.base.to_string() {
        return Err(argument("candidate base branch changed after review"));
    }
    let branch = format!("icr/candidate-{}", candidate.digest);
    let head_sha = remote_ref(root, remote, &format!("refs/heads/{branch}"))?
        .ok_or_else(|| argument("candidate branch is absent from remote"))?;
    let store = icr::maintenance::SqliteTaskStore::open(root.join(".icr/operations.sqlite"))
        .map_err(|error| CliError::Argument(format!("could not open operation state: {error}")))?;
    if !store.candidate_ref_matches(
        repository,
        &head_sha,
        &base_sha,
        &candidate.base,
        &candidate.digest.to_hex(),
    )? {
        return Err(argument(
            "remote candidate branch does not match its durable identity",
        ));
    }
    let reviewers = store.approved_github_reviewers(
        repository,
        pull_request,
        &head_sha,
        &base_sha,
        &candidate.base,
        &candidate.digest.to_hex(),
    )?;
    if reviewers.is_empty() {
        return Err(argument(
            "no allowlisted independent approval exists for this current candidate",
        ));
    }
    let candidate_path = root
        .join(".icr/candidates")
        .join(format!("{}.json", candidate.digest));
    let registry: Registry = serde_json::from_slice(
        &std::fs::read(candidate_path)
            .map_err(|_| argument("candidate artifact is unavailable"))?,
    )?;
    let evidence_bytes = read_evidence_bundle(evidence_bundle)?;
    let (mut artifacts, published_bundle) = evidence_artifacts(&registry, &evidence_bytes)?;
    artifacts.push((
        "evidence/subq-observations.json".to_owned(),
        published_bundle,
    ));
    let schema =
        icr::ledger::RegistrySchemaVersion::new(icr::ledger::RegistrySchemaVersion::CURRENT)?;
    let snapshot = icr::publication::generate_with_artifacts(
        &registry,
        schema,
        Some(candidate.base.clone()),
        artifacts,
    )?;
    let outcome = icr::publication::publish(&snapshot, output)?;
    if let icr::publication::PublicationOutcome::PublishedWithCleanupFailure { error, .. } =
        &outcome
    {
        eprintln!("warning: published, but cleanup failed: {error}");
    }
    icr::publication::verify(output)?;
    Ok(reviewers)
}

#[cfg(test)]
#[path = "snapshot/tests.rs"]
mod tests;
