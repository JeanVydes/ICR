//! Secure CLI composition for the authorized `SubQ` probe campaign.

use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct ProbeEvidenceBundle {
    raw_observations: Vec<icr::probe::LiveProbeReport>,
    norte_sdk_probes: Vec<icr::probe::SdkProbeReport>,
    probe_errors: Vec<String>,
    evidence_index: icr::evidence::EvidenceIndex,
    workflow_status: &'static str,
    knowledge_effect: &'static str,
    proposal: Option<icr::integration::Proposal>,
    proposal_phases: Option<Vec<icr::integration::Proposal>>,
    candidate: Option<serde_json::Value>,
}

/// Runs the bounded `SubQ` probes using the explicit provider environment variable.
pub fn execute_from_env(output: &Path) -> Result<(), String> {
    let token = std::env::var("SUBQ_API_KEY")
        .map_err(|_| "SUBQ_API_KEY is required for live provider probes".to_owned())?;
    if token.trim().is_empty() {
        return Err("SUBQ_API_KEY is empty".to_owned());
    }
    execute_bundle_with_token(&token, output, None)
}

/// Runs the live suite using a credential already validated by scheduler preflight.
pub fn execute_research_with_token(
    database: &Path,
    registry_path: &Path,
    token: &str,
    output: &Path,
    revision: &str,
    run_id: &str,
) -> Result<(), String> {
    let revision = revision
        .parse()
        .map_err(|_| "invalid task base revision".to_owned())?;
    execute_bundle_with_token(
        token,
        output,
        Some((database, registry_path, revision, run_id)),
    )
}

fn execute_bundle_with_token(
    token: &str,
    output: &Path,
    context: Option<(&Path, &Path, icr::identity::RevisionId, &str)>,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize probe runtime".to_owned())?;
    let (raw, sdk, errors) = runtime.block_on(collect_probe_reports(token));
    if raw.is_empty() {
        return Err(format!(
            "no raw provider observations were captured; errors: {}",
            errors.join(", ")
        ));
    }
    let mut evidence_index = super::probe_live::evidence_index(&raw)
        .map_err(|error| format!("evidence conversion failed: {error:?}"))?;
    let (proposal, proposal_phases, candidate) =
        if let Some((database, registry_path, base, run_id)) = context {
            let candidate = crate::research_candidate::integrate_live_evidence(
                database,
                registry_path,
                &base,
                run_id,
                &evidence_index,
                &raw,
                &crate::providers::subq::proposal::SubqProposalBuilder,
            )?;
            let proposal = serde_json::from_value(
                candidate
                    .get("proposal")
                    .cloned()
                    .ok_or_else(|| "candidate result omitted its proposal".to_owned())?,
            )
            .map_err(|error| format!("decoding generated proposal: {error}"))?;
            let phases = serde_json::from_value(
                candidate
                    .get("proposal_phases")
                    .cloned()
                    .ok_or_else(|| "candidate result omitted proposal phases".to_owned())?,
            )
            .map_err(|error| format!("decoding generated proposal phases: {error}"))?;
            evidence_index = serde_json::from_value(
                candidate
                    .get("candidate_evidence_index")
                    .cloned()
                    .ok_or_else(|| "candidate result omitted its evidence index".to_owned())?,
            )
            .map_err(|error| format!("decoding candidate evidence index: {error}"))?;
            (Some(proposal), Some(phases), Some(candidate))
        } else {
            (None, None, None)
        };
    let bundle = ProbeEvidenceBundle {
        raw_observations: raw,
        norte_sdk_probes: sdk,
        probe_errors: errors,
        evidence_index,
        workflow_status: if proposal.is_some() {
            "candidate_verified_pending_review"
        } else {
            "evidence_capture_only"
        },
        knowledge_effect: "no_claims_promoted",
        proposal,
        proposal_phases,
        candidate,
    };
    let report = serde_json::to_vec_pretty(&bundle)
        .map_err(|_| "could not encode probe report".to_owned())?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| "could not create evidence output directory".to_owned())?;
    }
    let temp = output.with_extension("json.tmp");
    std::fs::write(&temp, &report).map_err(|_| "could not write evidence report".to_owned())?;
    std::fs::rename(&temp, output).map_err(|_| "could not activate evidence report".to_owned())?;
    println!(
        "wrote {} bytes of raw and Norte probe evidence to {}",
        report.len(),
        output.display()
    );
    Ok(())
}

async fn collect_probe_reports(
    token: &str,
) -> (
    Vec<icr::probe::LiveProbeReport>,
    Vec<icr::probe::SdkProbeReport>,
    Vec<String>,
) {
    let mut raw = Vec::new();
    let mut sdk = Vec::new();
    let mut errors = Vec::new();
    match super::probe_live::probe_subq_chat(token).await {
        Ok(report) => raw.push(report),
        Err(error) => errors.push(format!("raw_chat:{error:?}")),
    }
    match super::probe_live::probe_subq_responses(token).await {
        Ok(report) => raw.push(report),
        Err(error) => errors.push(format!("raw_responses:{error:?}")),
    }
    match super::probe_live::probe_subq_documentation().await {
        Ok(reports) => raw.extend(reports),
        Err(error) => errors.push(format!("documentation:{error:?}")),
    }
    match super::probe_live::probe_subq_extended(token).await {
        Ok(reports) => raw.extend(reports),
        Err(error) => errors.push(format!("raw_extended:{error:?}")),
    }
    match super::probe_live::probe_subq_norte_chat(token).await {
        Ok(report) => sdk.push(report),
        Err(error) => errors.push(format!("norte_chat:{error:?}")),
    }
    match super::probe_live::probe_subq_norte_responses(token).await {
        Ok(report) => sdk.push(report),
        Err(error) => errors.push(format!("norte_responses:{error:?}")),
    }
    (raw, sdk, errors)
}
