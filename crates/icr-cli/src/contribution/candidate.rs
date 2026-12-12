//! Candidate export verification and materialization.

use std::{io::Write, path::Path};

use icr::{
    Registry,
    identity::{CandidateId, RevisionId},
    integration::{Proposal, Semantics, integrate},
};
use serde::Serialize;

use crate::cli::CliError;

use super::{git, read_bounded, read_review, verify_registry_revision};

#[derive(Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CandidateExport {
    pub(super) candidate: CandidateId,
    pub(super) proposal: Proposal,
}

pub(super) fn write_candidate(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    if let Ok(existing) = std::fs::read(path) {
        if existing == bytes {
            return Ok(());
        }
        return Err(CliError::Argument(
            "candidate output already exists with different content".to_owned(),
        ));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|error| CliError::Argument(format!("creating candidate directory: {error}")))?;
    let name = path
        .file_name()
        .ok_or_else(|| CliError::Argument("candidate output must name a file".to_owned()))?;
    let mut temporary_name = name.to_os_string();
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary = parent.join(temporary_name);
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| CliError::Argument(format!("staging candidate: {error}")))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|error| CliError::Argument(format!("writing candidate: {error}")))?;
        std::fs::hard_link(&temporary, path).map_err(|error| {
            CliError::Argument(format!("activating candidate without replacement: {error}"))
        })?;
        std::fs::remove_file(&temporary).map_err(|error| {
            CliError::Argument(format!("removing candidate staging file: {error}"))
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

fn read_candidate(
    path: &Path,
    registry_path: &Path,
) -> Result<(CandidateExport, Registry, icr::ledger::ChangeSet), CliError> {
    let bytes = read_bounded(path)?;
    let candidate: CandidateExport = serde_json::from_slice(&bytes)?;
    let base = Registry::load(registry_path)?;
    let revision = candidate.candidate.base.clone();
    let repository = verify_registry_revision(registry_path, &revision)?;
    let mut semantics = Semantics::new();
    for value in git(&repository, ["rev-list", "--all"])?.lines() {
        if let Ok(known) = value.parse::<RevisionId>() {
            semantics.record_revision(known);
        }
    }
    semantics.record_revision(revision.clone());
    let replay = integrate(&base, &candidate.proposal, &revision, &semantics)?;
    if replay.identity != candidate.candidate {
        return Err(CliError::Argument(
            "candidate export does not match the result of integrating its proposal".to_owned(),
        ));
    }
    let diff = icr::ledger::diff(&base, &replay.candidate, revision.clone(), revision)?;
    Ok((candidate, replay.candidate, diff))
}

/// Verifies a candidate export's typed dataset and content identity.
pub(crate) fn verify_candidate(path: &Path, registry: &Path) -> Result<(), CliError> {
    let (candidate, _, diff) = read_candidate(path, registry)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": candidate.candidate,
            "proposal": candidate.proposal.id,
            "valid": true,
            "semantic_changes": diff.changes.len(),
        }))?
    );
    Ok(())
}

/// Prints the semantic diff attached to a verified candidate export.
pub(crate) fn diff_candidate(path: &Path, registry: &Path) -> Result<(), CliError> {
    let (_, _, diff) = read_candidate(path, registry)?;
    println!("{}", serde_json::to_string_pretty(&diff)?);
    Ok(())
}

/// Materializes a verified candidate into a new Registry dataset directory.
pub(crate) fn materialize_candidate(
    path: &Path,
    output: &Path,
    registry: &Path,
) -> Result<(), CliError> {
    let (candidate, registry_candidate, _) = read_candidate(path, registry)?;
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|error| CliError::Argument(format!("creating output parent: {error}")))?;
    let name = output
        .file_name()
        .ok_or_else(|| CliError::Argument("output must name a directory".to_owned()))?;
    let mut temporary_name = name.to_os_string();
    temporary_name.push(format!(".{}.staging", std::process::id()));
    let staging = parent.join(temporary_name);
    std::fs::create_dir(&staging)
        .map_err(|error| CliError::Argument(format!("staging candidate Registry: {error}")))?;
    let result = write_registry(&registry_candidate, &staging)
        .and_then(|()| Registry::load(&staging).map(|_| ()).map_err(CliError::from))
        .and_then(|()| {
            activate_directory(&staging, output)
                .map_err(|error| CliError::Argument(format!("activating Registry: {error}")))
        });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": candidate.candidate,
            "materialized": output,
        }))?
    );
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple", target_os = "redox"))]
fn activate_directory(staging: &Path, output: &Path) -> std::io::Result<()> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        staging,
        rustix::fs::CWD,
        output,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .map_err(std::io::Error::from)
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", target_os = "redox")))]
fn activate_directory(staging: &Path, output: &Path) -> std::io::Result<()> {
    // Reserving the destination with mkdir is atomic and rejects dangling
    // symlinks. Moving staged children into this owned directory cannot replace
    // another writer's destination; failures remove the incomplete result.
    std::fs::create_dir(output)?;
    let result = (|| {
        for entry in std::fs::read_dir(staging)? {
            let entry = entry?;
            std::fs::rename(entry.path(), output.join(entry.file_name()))?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(output);
    }
    result?;
    std::fs::remove_dir(staging)
}

fn write_registry(registry: &Registry, root: &Path) -> Result<(), CliError> {
    for (relative, bytes) in registry.materialized_files()? {
        let path = root.join(relative);
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent).map_err(|error| {
            CliError::Argument(format!("creating {}: {error}", parent.display()))
        })?;
        std::fs::write(&path, bytes)
            .map_err(|error| CliError::Argument(format!("writing {}: {error}", path.display())))?;
    }
    Ok(())
}

/// Checks a review report against the candidate identity it claims to review.
pub(crate) fn check_review(
    review: &Path,
    candidate: &str,
    candidate_file: &Path,
    registry: &Path,
) -> Result<(), CliError> {
    let (base, digest) = candidate
        .split_once('@')
        .ok_or_else(|| CliError::Argument("the candidate is <base>@<digest>".to_owned()))?;
    let base: RevisionId = base
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {base}")))?;
    let digest = digest
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid digest: {digest}")))?;
    let identity = CandidateId::new(base, digest);
    let (verified, _, _) = read_candidate(candidate_file, registry)?;
    if verified.candidate != identity {
        return Err(CliError::Argument(
            "review identity does not match the verified candidate export".to_owned(),
        ));
    }
    let report = read_review(review)?;
    report.check(&identity)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "candidate": identity.to_string(),
            "report_outcome": report.outcome,
            "reviewer_recorded": report.reviewer.reviewer,
            "independent_authorization": false,
            "blocking": report.blocking_findings().len(),
        }))?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::CandidateExport;
    use crate::contribution::ensure_candidate_size;

    fn sample() -> CandidateExport {
        serde_json::from_value(serde_json::json!({
            "candidate": {
                "base": "0000000000000000000000000000000000000000",
                "digest": "0000000000000000000000000000000000000000000000000000000000000000"
            },
            "proposal": {
                "schema_version": "1",
                "id": "fixture/proposal",
                "base": "0000000000000000000000000000000000000000",
                "origin": {"kind": "contributor", "contributor": "fixture"},
                "created_at": "2026-01-01T00:00:00Z",
                "changes": []
            }
        }))
        .expect("deserializes candidate export")
    }

    #[test]
    fn candidate_export_contains_the_replay_input_without_a_registry_copy() {
        let document = serde_json::to_value(sample()).expect("serializes");
        assert!(document.get("proposal").is_some());
        assert!(document.get("candidate").is_some());
        assert!(document.get("registry").is_none());
    }

    #[test]
    fn rejects_an_oversized_candidate_before_it_can_be_written() {
        let oversized = vec![0; 4 * 1024 * 1024 + 1];
        let error = ensure_candidate_size(&oversized)
            .expect_err("oversized candidate must fail at production time");
        assert!(error.to_string().contains("candidate export exceeds"));
    }

    #[test]
    fn candidate_export_stays_within_the_verification_input_limit() {
        let bytes = serde_json::to_vec(&sample()).expect("serializes compact candidate");
        ensure_candidate_size(&bytes).expect("produced export is consumable");
    }

    #[test]
    fn rejects_the_legacy_full_registry_candidate_shape() {
        let mut document = serde_json::to_value(sample()).expect("serializes");
        document["registry"] = serde_json::json!({});
        assert!(serde_json::from_value::<CandidateExport>(document).is_err());
    }
}
