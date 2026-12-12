use std::path::Path;

use icr::{Registry, identity::CandidateId};

use super::{
    super::CliError,
    argument, check_candidate_artifact,
    git::{remote_ref, validate_relative_path},
};

const EVIDENCE_BUNDLE_LIMIT: usize = 64 * 1024 * 1024;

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
    let evidence_bytes = std::fs::read(evidence_bundle)
        .map_err(|_| argument("candidate evidence bundle is unavailable"))?;
    if evidence_bytes.len() > EVIDENCE_BUNDLE_LIMIT {
        return Err(argument("candidate evidence bundle exceeds the size limit"));
    }
    let mut artifacts = evidence_artifacts(&registry, &evidence_bytes)?;
    artifacts.push(("evidence/subq-observations.json".to_owned(), evidence_bytes));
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

fn evidence_artifacts(
    registry: &Registry,
    bytes: &[u8],
) -> Result<Vec<(String, Vec<u8>)>, CliError> {
    use base64::Engine as _;
    use sha2::{Digest as _, Sha256};

    let bundle: serde_json::Value = serde_json::from_slice(bytes)?;
    let index: icr::evidence::EvidenceIndex = serde_json::from_value(
        bundle
            .get("evidence_index")
            .cloned()
            .ok_or_else(|| argument("evidence bundle has no index"))?,
    )?;
    if serde_json::to_value(&index)? != serde_json::to_value(registry.evidence())? {
        return Err(argument(
            "evidence bundle index does not match the candidate",
        ));
    }
    let mut observed = std::collections::BTreeSet::new();
    let reports = bundle
        .get("raw_observations")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| argument("candidate evidence bundle has no raw observations"))?;
    let mut artifacts = std::collections::BTreeMap::<String, Vec<u8>>::new();
    let mut total = 0_usize;
    for report in reports {
        for (kind, digest_field, bytes_field) in [
            ("request", "request_sha256", "request_evidence_base64"),
            ("response", "response_sha256", "response_evidence_base64"),
        ] {
            let digest = report
                .get(digest_field)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| argument("candidate evidence report omits a digest"))?;
            let encoded = report
                .get(bytes_field)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| argument("candidate evidence report omits native bytes"))?;
            let native = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| argument("candidate evidence bytes are malformed"))?;
            total = total
                .checked_add(native.len())
                .ok_or_else(|| argument("candidate evidence byte count overflow"))?;
            if native.len() > 1_048_576 || total > 32 * 1_048_576 {
                return Err(argument(
                    "native evidence exceeds the 32 MiB publication bound",
                ));
            }
            if format!("{:x}", Sha256::digest(&native)) != digest {
                return Err(argument("native evidence digest does not match its bytes"));
            }
            observed.insert(format!("sha256:{digest}"));
            let path = format!("evidence/sha256/{digest}.{kind}.bin");
            match artifacts.insert(path, native.clone()) {
                Some(previous) if previous != native => {
                    return Err(argument("native evidence artifact identity collided"));
                }
                Some(_) | None => {}
            }
        }
    }
    for observation in index.observations.values() {
        if observation
            .artifacts
            .iter()
            .any(|artifact| !observed.contains(artifact))
        {
            return Err(argument(
                "candidate evidence bundle omits a referenced probe artifact",
            ));
        }
    }
    for revision in index.revisions.values() {
        if !observed.contains(&format!("sha256:{}", revision.digest.to_hex())) {
            return Err(argument(
                "candidate evidence bundle omits a source revision artifact",
            ));
        }
    }
    Ok(artifacts.into_iter().collect())
}
