use std::{
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use icr::{
    Registry,
    identity::{CandidateId, RevisionId},
};

use super::super::CliError;

pub(crate) fn parse_candidate(value: &str) -> Result<CandidateId, CliError> {
    let (base, digest) = value
        .split_once('@')
        .ok_or_else(|| argument("the candidate is <base>@<digest>"))?;
    let base: RevisionId = base
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid revision: {base}")))?;
    let digest = digest
        .parse()
        .map_err(|_| CliError::Argument(format!("invalid digest: {digest}")))?;
    Ok(CandidateId::new(base, digest))
}

pub(crate) fn persist_candidate(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .ok_or_else(|| argument("candidate path has no parent"))?;
    let temporary = parent.join(format!(
        ".candidate-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|_| argument("could not create candidate staging file"))?;
    if file.write_all(bytes).is_err() || file.sync_all().is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Err(argument("could not persist candidate artifact"));
    }
    drop(file);
    if std::fs::rename(&temporary, path).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return match std::fs::read(path) {
            Ok(existing) if existing == bytes => Ok(()),
            _ => Err(argument("could not publish candidate artifact")),
        };
    }
    std::fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| argument("could not sync candidate directory"))
}

pub(crate) fn materialize_candidate_evidence(
    repository: &Path,
    candidate: &CandidateId,
    output_registry: &Path,
) -> Result<(), CliError> {
    let publication = repository
        .join(".icr/candidates")
        .join(candidate.digest.to_string())
        .join("publication");
    let manifest = icr::publication::verify(&publication)
        .map_err(|_| argument("candidate publication or evidence is invalid"))?;
    let generation = std::fs::canonicalize(&publication)
        .map_err(|_| argument("candidate publication generation is unavailable"))?;
    let evidence_artifacts: Vec<_> = manifest
        .artifacts
        .into_iter()
        .filter(|artifact| artifact.path.starts_with("evidence/"))
        .collect();
    if evidence_artifacts.is_empty() {
        return Ok(());
    }
    let target_root = output_registry.join("evidence-artifacts");
    for artifact in &evidence_artifacts {
        let source = generation.join(&artifact.path);
        let target = target_root.join(&artifact.path);
        let parent = target
            .parent()
            .ok_or_else(|| argument("candidate evidence path has no parent"))?;
        std::fs::create_dir_all(parent)
            .map_err(|_| argument("could not create candidate evidence directory"))?;
        std::fs::copy(source, target)
            .map_err(|_| argument("could not materialize candidate evidence bytes"))?;
    }
    let index = serde_json::json!({
        "candidate": candidate,
        "artifacts": evidence_artifacts
    });
    std::fs::write(
        target_root.join("manifest.json"),
        serde_json::to_vec_pretty(&index)?,
    )
    .map_err(|_| argument("could not write candidate evidence manifest"))?;
    Ok(())
}

pub(crate) fn check_candidate_artifact(
    operation_dir: &Path,
    candidate: &CandidateId,
) -> Result<(), CliError> {
    let path = operation_dir
        .join("candidates")
        .join(format!("{}.json", candidate.digest));
    let bytes = std::fs::read(&path).map_err(|_| {
        CliError::Argument(format!("candidate artifact is missing: {}", path.display()))
    })?;
    let registry: Registry = serde_json::from_slice(&bytes)?;
    let digest = icr::canonical::canonical_digest(&serde_json::to_value(&registry)?)?;
    if digest != candidate.digest {
        return Err(argument("candidate artifact digest does not match"));
    }
    let store = icr::maintenance::SqliteTaskStore::open(operation_dir.join("operations.sqlite"))
        .map_err(|error| CliError::Argument(format!("could not open operation state: {error}")))?;
    if !store
        .candidate_was_admitted(&candidate.base, &candidate.digest.to_hex())
        .map_err(|error| {
            CliError::Argument(format!("could not verify candidate admission: {error}"))
        })?
    {
        return Err(argument("candidate identity was not durably admitted"));
    }
    Ok(())
}

fn argument(message: &'static str) -> CliError {
    CliError::Argument(message.to_owned())
}
