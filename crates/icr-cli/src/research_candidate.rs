//! Turns live research evidence into a validated, review-pending candidate.

use std::{
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use icr::{
    Registry,
    evidence::EvidenceIndex,
    identity::RevisionId,
    integration::{Proposal, Semantics, integrate},
};

mod evidence_artifacts;

/// Provider-supplied mapping from observations to a validated proposal.
pub(crate) trait ProposalBuilder: Send + Sync {
    /// Builds one proposal without applying it to the base Registry.
    fn build_proposal(
        &self,
        base: &Registry,
        revision: &RevisionId,
        run_id: &str,
        evidence: &EvidenceIndex,
        reports: &[icr::probe::LiveProbeReport],
    ) -> Result<Proposal, String>;

    /// Builds ordered proposals when the research requires structural and
    /// semantic changes to be admitted separately. Existing builders can keep
    /// returning one atomic proposal.
    fn build_phases(
        &self,
        base: &Registry,
        revision: &RevisionId,
        run_id: &str,
        evidence: &EvidenceIndex,
        reports: &[icr::probe::LiveProbeReport],
    ) -> Result<Vec<Proposal>, String> {
        Ok(vec![self.build_proposal(
            base, revision, run_id, evidence, reports,
        )?])
    }
}

/// Integrates live evidence, persists the candidate, and verifies a publication snapshot.
pub(crate) fn integrate_live_evidence(
    database: &Path,
    registry_path: &Path,
    revision: &RevisionId,
    run_id: &str,
    evidence: &EvidenceIndex,
    reports: &[icr::probe::LiveProbeReport],
    builder: &dyn ProposalBuilder,
) -> Result<serde_json::Value, String> {
    let base = Registry::load(registry_path).map_err(|error| error.to_string())?;
    if evidence.observations.is_empty() || reports.is_empty() {
        return Err("live research produced no observations".to_owned());
    }
    let proposals = builder.build_phases(&base, revision, run_id, evidence, reports)?;
    let proposal = proposals
        .first()
        .ok_or_else(|| "research builder returned no proposal phases".to_owned())?;
    let mut history = Semantics::new();
    history.record_revision(revision.clone());
    let mut candidate = base.clone();
    let mut integrated = None;
    for phase in &proposals {
        let result = integrate(&candidate, phase, revision, &history).map_err(|error| {
            format!(
                "candidate integration failed in phase {}: {error}",
                phase.id
            )
        })?;
        history
            .admit(phase)
            .map_err(|error| format!("admitting proposal phase in memory: {error}"))?;
        candidate = result.candidate.clone();
        integrated = Some(result);
    }
    let integrated =
        integrated.ok_or_else(|| "research builder returned no proposal phases".to_owned())?;

    let operation_root = registry_path.parent().unwrap_or_else(|| Path::new("."));
    let operation_dir = operation_root.join(".icr");
    let candidate_dir = operation_dir.join("candidates");
    std::fs::create_dir_all(&candidate_dir)
        .map_err(|error| format!("creating candidate store: {error}"))?;
    let candidate_path = candidate_dir.join(format!("{}.json", integrated.identity.digest));
    let store = icr::maintenance::SqliteTaskStore::open(database)
        .map_err(|error| format!("opening operational store: {error}"))?;
    let candidate_digest = integrated.identity.digest.to_hex();
    for phase in &proposals {
        let fingerprint = icr::canonical::canonical_digest(
            &serde_json::to_value(phase).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?
        .to_hex();
        match store
            .admit_proposal(phase.id.as_str(), &fingerprint, revision, &candidate_digest)
            .map_err(|error| format!("admitting proposal phase: {error}"))?
        {
            icr::maintenance::DeliveryAdmission::Admitted
            | icr::maintenance::DeliveryAdmission::Duplicate => {}
            icr::maintenance::DeliveryAdmission::Conflict => {
                return Err(format!(
                    "proposal phase {} conflicts with its previous admission",
                    phase.id
                ));
            }
        }
    }

    let candidate_bytes = serde_json::to_vec_pretty(&candidate)
        .map_err(|error| format!("encoding candidate: {error}"))?;
    write_immutable(&candidate_path, &candidate_bytes)?;

    let delta = icr::ledger::diff(&base, &candidate, revision.clone(), revision.clone())
        .map_err(|error| error.to_string())?;
    let schema_version =
        icr::ledger::RegistrySchemaVersion::new(icr::ledger::RegistrySchemaVersion::CURRENT)
            .map_err(|error| error.to_string())?;
    let (publication_artifacts, artifact_index) =
        evidence_artifacts::publication_artifacts(reports)?;
    let snapshot = icr::publication::generate_with_artifacts(
        &integrated.candidate,
        schema_version,
        Some(revision.clone()),
        publication_artifacts,
    )
    .map_err(|error| format!("generating candidate snapshot: {error}"))?;
    let publication_dir = candidate_dir
        .join(integrated.identity.digest.to_string())
        .join("publication");
    icr::publication::publish(&snapshot, &publication_dir)
        .map_err(|error| format!("publishing candidate snapshot: {error}"))?;
    let manifest = icr::publication::verify(&publication_dir)
        .map_err(|error| format!("verifying candidate snapshot: {error}"))?;
    Ok(serde_json::json!({
        "proposal": proposal,
        "proposal_phases": proposals,
        "candidate_identity": integrated.identity,
        "candidate_evidence_index": integrated.candidate.evidence(),
        "candidate_artifact": candidate_path,
        "semantic_changes": delta.changes,
        "native_evidence_artifacts": artifact_index,
        "candidate_publication": {
            "directory": publication_dir,
            "verified_artifacts": manifest.artifacts.len(),
            "dataset_digest": manifest.dataset_digest,
            "status": "verified_pending_review"
        },
        "review_status": "pending_independent_review",
        "knowledge_claims_promoted": 0
    }))
}

fn write_immutable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    match std::fs::read(path) {
        Ok(existing) if existing == bytes => return Ok(()),
        Ok(_) => return Err("candidate digest is already bound to different bytes".to_owned()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("reading existing candidate: {error}")),
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = parent.join(format!(
        ".candidate-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("staging candidate: {error}"))?;
    if file.write_all(bytes).is_err() || file.sync_all().is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Err("could not persist candidate artifact".to_owned());
    }
    drop(file);
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        if std::fs::read(path).is_ok_and(|existing| existing == bytes) {
            return Ok(());
        }
        return Err(format!("activating candidate: {error}"));
    }
    std::fs::File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| format!("syncing candidate directory: {error}"))
}
