//! The contribution commands: submit, integrate and review.

use std::path::Path;
use std::process::Command;

use icr::{
    Registry,
    contribution::ContributionState,
    identity::{CandidateId, RevisionId},
    integration::{Proposal, Semantics, integrate},
    review::{ReviewOutcome, ReviewReport},
};

use crate::CliError;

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
    semantics.record_revision(revision.clone());
    let integrated = integrate(&base, &proposal, &revision, &semantics)?;
    let changes = icr::ledger::diff(&base, &integrated.candidate, revision.clone(), revision)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "proposal": integrated.id,
            "candidate": integrated.identity.to_string(),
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
    let report = read_review(review)?;
    report.check(&candidate)?;
    let blocking = report.blocking_findings().len();
    let state = match &report.outcome {
        ReviewOutcome::Accepted { .. } => ContributionState::Approved {
            proposal: "cli/review"
                .parse()
                .map_err(|_| CliError::Argument("invalid id".to_owned()))?,
            candidate: candidate.clone(),
            review: Box::new(report),
        },
        ReviewOutcome::ChangesRequested { reason } | ReviewOutcome::Inconclusive { reason } => {
            ContributionState::Rejected {
                proposal: "cli/review"
                    .parse()
                    .map_err(|_| CliError::Argument("invalid id".to_owned()))?,
                reason: reason.clone(),
            }
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": candidate.to_string(),
            "state": state,
            "blocking": blocking,
        }))?
    );
    Ok(())
}
