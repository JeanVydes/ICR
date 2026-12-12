//! Proposal integration and review report validation.

use std::{path::Path, process::Command};

use icr::{
    Registry,
    identity::RevisionId,
    integration::{Proposal, Semantics, integrate},
    review::ReviewReport,
};

use crate::cli::CliError;

const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;

mod candidate;
pub(crate) use candidate::{check_review, diff_candidate, materialize_candidate, verify_candidate};

/// Reads a proposal from a JSON file.
fn read_proposal(path: &Path) -> Result<Proposal, CliError> {
    let bytes = read_bounded(path)?;
    serde_json::from_slice(&bytes).map_err(CliError::Encoding)
}

/// Reads a review report from a JSON file.
fn read_review(path: &Path) -> Result<ReviewReport, CliError> {
    let bytes = read_bounded(path)?;
    serde_json::from_slice(&bytes).map_err(CliError::Encoding)
}

pub(super) fn read_bounded(path: &Path) -> Result<Vec<u8>, CliError> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| CliError::Argument(format!("reading {}: {error}", path.display())))?;
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(CliError::Argument(format!(
            "{} exceeds the {MAX_INPUT_BYTES}-byte input limit",
            path.display()
        )));
    }
    std::fs::read(path)
        .map_err(|error| CliError::Argument(format!("reading {}: {error}", path.display())))
}

/// Integrates a proposal against a dataset and writes a deterministic private
/// candidate export. The canonical Registry is never modified.
pub(crate) fn integrate_proposal(
    registry: &Path,
    revision: &str,
    proposal_path: &Path,
    output: Option<&Path>,
) -> Result<(), CliError> {
    let base = Registry::load(registry)?;
    let revision: RevisionId = revision
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {revision}")))?;
    let repository = registry
        .canonicalize()
        .map_err(|error| CliError::Argument(format!("could not resolve Registry path: {error}")))?;
    let head = git(&repository, ["rev-parse", "HEAD"])?;
    if head != revision.to_string() {
        return Err(CliError::Argument(
            "the supplied revision does not match the repository HEAD".to_owned(),
        ));
    }
    let proposal = read_proposal(proposal_path)?;
    let history_text = git(&repository, ["rev-list", "--all"])?;
    let mut semantics = Semantics::new();
    for value in history_text.lines() {
        if let Ok(known) = value.parse::<RevisionId>() {
            semantics.record_revision(known);
        }
    }
    semantics.record_revision(revision.clone());
    let integrated = integrate(&base, &proposal, &revision, &semantics)?;
    let diff = icr::ledger::diff(&base, &integrated.candidate, revision.clone(), revision)?;
    let document = candidate::CandidateExport {
        candidate: integrated.identity.clone(),
        proposal: proposal.clone(),
        registry: integrated.candidate.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&document)?;
    let default_output = Path::new(".icr")
        .join("candidates")
        .join(format!("{}.json", integrated.identity.digest.to_hex()));
    let output = output.unwrap_or(&default_output);
    candidate::write_candidate(output, &bytes)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "proposal": integrated.id,
            "candidate": integrated.identity,
            "candidate_export": output,
            "base_matched": integrated.base_matched,
            "changes": integrated.reports.len(),
            "semantic_diff": diff,
        }))?
    );
    Ok(())
}

/// Validates and integrates a proposal in memory without writing candidate files.
pub(crate) fn validate_proposal(
    registry: &Path,
    revision: &str,
    proposal_path: &Path,
) -> Result<(), CliError> {
    let base = Registry::load(registry)?;
    let revision: RevisionId = revision
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {revision}")))?;
    let repository = registry
        .canonicalize()
        .map_err(|error| CliError::Argument(format!("could not resolve Registry path: {error}")))?;
    if git(&repository, ["rev-parse", "HEAD"])? != revision.to_string() {
        return Err(CliError::Argument(
            "the supplied revision does not match the repository HEAD".to_owned(),
        ));
    }
    let history_text = git(&repository, ["rev-list", "--all"])?;
    let mut semantics = Semantics::new();
    for value in history_text.lines() {
        if let Ok(known) = value.parse::<RevisionId>() {
            semantics.record_revision(known);
        }
    }
    semantics.record_revision(revision.clone());
    let proposal = read_proposal(proposal_path)?;
    let integrated = integrate(&base, &proposal, &revision, &semantics)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "valid": true,
            "proposal": integrated.id,
            "candidate": integrated.identity,
            "base_matched": integrated.base_matched,
            "changes": integrated.reports.len(),
        }))?
    );
    Ok(())
}

pub(super) fn git<const N: usize>(
    repository: &Path,
    arguments: [&str; N],
) -> Result<String, CliError> {
    let output = Command::new("git")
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
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
