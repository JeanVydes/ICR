//! The contribution commands: submit, integrate and review.

use std::path::Path;
use std::process::Command;

use icr::{
    Registry,
    identity::{CandidateId, RevisionId},
    integration::{Proposal, Semantics, integrate},
    review::ReviewReport,
};

use crate::cli::CliError;

mod github_publish;

/// Reads a proposal from a JSON file.
pub(crate) fn read_proposal(path: &Path) -> Result<Proposal, CliError> {
    let bytes = std::fs::read(path).map_err(|error| CliError::Argument(error.to_string()))?;
    serde_json::from_slice(&bytes).map_err(CliError::Encoding)
}

/// Reads a review report from a JSON file.
pub(crate) fn read_review(path: &Path) -> Result<ReviewReport, CliError> {
    let bytes = std::fs::read(path).map_err(|error| CliError::Argument(error.to_string()))?;
    serde_json::from_slice(&bytes).map_err(CliError::Encoding)
}

/// Integrates a proposal against a dataset and prints the candidate identity
/// and its semantic changes.
///
/// The revision is supplied by the caller because a Registry directory does not
/// carry its Git identity: the integration authority is the repository, not the
/// filesystem.
pub(crate) fn integrate_proposal(
    registry: &Path,
    revision: &str,
    proposal: &Path,
) -> Result<(), CliError> {
    let base = Registry::load(registry)?;
    let revision: RevisionId = revision
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {revision}")))?;
    let head = Command::new("git")
        .arg("-C")
        .arg(registry)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|_| CliError::Argument("could not resolve the repository HEAD".to_owned()))?;
    if !head.status.success()
        || String::from_utf8_lossy(&head.stdout).trim() != revision.to_string()
    {
        return Err(CliError::Argument(
            "the supplied revision does not match the repository HEAD".to_owned(),
        ));
    }
    let proposal = read_proposal(proposal)?;
    let mut semantics = Semantics::new();
    let history = Command::new("git")
        .arg("-C")
        .arg(registry)
        .args(["rev-list", "--all"])
        .output()
        .map_err(|_| CliError::Argument("could not read repository history".to_owned()))?;
    if !history.status.success() {
        return Err(CliError::Argument(
            "could not read repository history".to_owned(),
        ));
    }
    for value in String::from_utf8_lossy(&history.stdout).lines() {
        if let Ok(known) = value.parse::<RevisionId>() {
            semantics.record_revision(known);
        }
    }
    semantics.record_revision(revision.clone());
    let integrated = integrate(&base, &proposal, &revision, &semantics)?;
    let changes = icr::ledger::diff(
        &base,
        &integrated.candidate,
        revision.clone(),
        revision.clone(),
    )?;
    let operation_root = registry.parent().unwrap_or_else(|| Path::new("."));
    let operation_dir = operation_root.join(".icr");
    std::fs::create_dir_all(&operation_dir)
        .map_err(|_| CliError::Argument("could not create operation-state directory".to_owned()))?;
    let candidate_dir = operation_dir.join("candidates");
    std::fs::create_dir_all(&candidate_dir)
        .map_err(|_| CliError::Argument("could not create candidate directory".to_owned()))?;
    let candidate_path = candidate_dir.join(format!("{}.json", integrated.identity.digest));
    let candidate_bytes = serde_json::to_vec_pretty(&integrated.candidate)?;
    match std::fs::read(&candidate_path) {
        Ok(existing) if existing != candidate_bytes => {
            return Err(CliError::Argument(
                "candidate identity is already bound to different content".to_owned(),
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            github_publish::persist_candidate(&candidate_path, &candidate_bytes)?;
        }
        Err(_) => {
            return Err(CliError::Argument(
                "could not read existing candidate artifact".to_owned(),
            ));
        }
    }
    let store = icr::maintenance::SqliteTaskStore::open(operation_dir.join("operations.sqlite"))
        .map_err(|error| CliError::Argument(format!("could not open operation state: {error}")))?;
    let fingerprint = icr::canonical::canonical_digest(&serde_json::to_value(&proposal)?)?.to_hex();
    let admission = store
        .admit_proposal(
            &proposal.id.to_string(),
            &fingerprint,
            &revision,
            &integrated.identity.digest.to_hex(),
        )
        .map_err(|error| CliError::Argument(format!("could not admit proposal: {error}")))?;
    if admission == icr::maintenance::DeliveryAdmission::Conflict {
        return Err(CliError::Argument(format!(
            "proposal admission result: {admission:?}"
        )));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "proposal": integrated.id,
            "candidate": integrated.identity.to_string(),
            "candidate_artifact": candidate_path,
            "base_matched": integrated.base_matched,
            "changes": changes.changes,
        }))?
    );
    Ok(())
}

/// Checks a review report against the candidate it claims to review and
/// prints the resulting contribution state.
pub(crate) fn check_review(review: &Path, candidate: &str) -> Result<(), CliError> {
    let (base, digest) = candidate
        .split_once('@')
        .ok_or_else(|| CliError::Argument("the candidate is <base>@<digest>".to_owned()))?;
    let base: RevisionId = base
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {base}")))?;
    let digest = digest
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid digest: {digest}")))?;
    let candidate = CandidateId::new(base, digest);
    github_publish::check_candidate_artifact(Path::new(".icr"), &candidate)?;
    let report = read_review(review)?;
    report.check(&candidate)?;
    let blocking = report.blocking_findings().len();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": candidate.to_string(),
            "candidate_artifact_verified": true,
            "report_outcome": report.outcome,
            "reviewer_recorded": report.reviewer.reviewer,
            "independent_authorization": false,
            "blocking": blocking,
        }))?
    );
    Ok(())
}

/// Opens a draft pull request for a branch associated with a persisted candidate.
#[allow(
    clippy::too_many_arguments,
    reason = "the command passes explicit GitHub repository, branch and candidate parameters"
)]
pub(crate) fn open_github_pr(
    repository: &str,
    repo_path: &Path,
    registry_dir: &Path,
    remote: &str,
    base: &str,
    title: &str,
    body: &str,
    candidate: &str,
) -> Result<(), CliError> {
    let identity = github_publish::parse_candidate(candidate)?;
    let root = repo_path.canonicalize().map_err(|error| {
        CliError::Argument(format!("could not resolve repository path: {error}"))
    })?;
    github_publish::check_candidate_artifact(&root.join(".icr"), &identity)?;
    let head =
        github_publish::push_candidate(&root, repository, registry_dir, remote, base, &identity)?;
    let token = std::env::var("GITHUB_TOKEN")
        .map_err(|_| CliError::Argument("GITHUB_TOKEN is required".to_owned()))?;
    let client = icr::contribution::github_pr::GitHubPrClient::new(
        token,
        "https://api.github.com/"
            .parse()
            .map_err(|_| CliError::Argument("invalid fixed GitHub API URL".to_owned()))?,
    )
    .map_err(|error| CliError::Argument(error.to_string()))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| CliError::Argument("could not initialize async runtime".to_owned()))?;
    let body = format!("{body}\n\nICR candidate identity: {candidate}");
    let pull = runtime
        .block_on(client.create_pull_request(repository, &head, base, title, &body, true))
        .map_err(|error| CliError::Argument(error.to_string()))?;
    println!(
        "{}",
        serde_json::json!({
            "number": pull.number,
            "url": pull.html_url,
            "draft": true,
        })
    );
    Ok(())
}

/// Publishes a candidate snapshot only after an authenticated, allowlisted
/// GitHub review event approves its current remote commit.
#[allow(
    clippy::too_many_arguments,
    reason = "snapshot publication binds repository, pull request, candidate, evidence and output"
)]
pub(crate) fn publish_candidate_snapshot(
    repository: &str,
    repo_path: &Path,
    registry_dir: &Path,
    remote: &str,
    base_branch: &str,
    pull_request: u64,
    candidate: &str,
    evidence_bundle: &Path,
    output: &Path,
) -> Result<(), CliError> {
    let identity = github_publish::parse_candidate(candidate)?;
    let root = repo_path.canonicalize().map_err(|error| {
        CliError::Argument(format!("could not resolve repository path: {error}"))
    })?;
    let reviewers = github_publish::publish_reviewed_snapshot(
        &root,
        repository,
        registry_dir,
        remote,
        base_branch,
        pull_request,
        &identity,
        evidence_bundle,
        output,
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": identity.to_string(),
            "reviewers": reviewers,
            "published": output,
        }))?
    );
    Ok(())
}
