//! Host-controlled execution of bounded, preconfigured research tasks.

use std::path::Path;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResearchConfig {
    max_steps: u32,
    max_requests: u32,
    max_probes: u32,
    probes: Vec<ProbeInput>,
    proposal: icr::integration::Proposal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeInput {
    spec: icr::probe::ProbeSpec,
    response: ResponseFixture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResponseFixture {
    status: u16,
    body: serde_json::Value,
    framing: Option<String>,
}

/// Runs configured probes under the bounded research authority and writes a reviewable result.
pub(crate) fn execute(
    registry_path: &Path,
    revision: &str,
    config_path: &Path,
    output: &Path,
) -> Result<(), String> {
    let revision: icr::identity::RevisionId = revision
        .parse()
        .map_err(|_| "invalid research base revision".to_owned())?;
    let registry = icr::Registry::load(registry_path).map_err(|error| error.to_string())?;
    let bytes =
        std::fs::read(config_path).map_err(|error| format!("reading research config: {error}"))?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("research config exceeds 4 MiB".to_owned());
    }
    let config: ResearchConfig = serde_json::from_slice(&bytes)
        .map_err(|error| format!("decoding research config: {error}"))?;
    if config.probes.is_empty() || config.probes.len() > 32 {
        return Err("research config must contain 1 to 32 bounded probes".to_owned());
    }
    if config.proposal.base != revision {
        return Err("proposal base does not match the task revision".to_owned());
    }
    let authorized_probes: Vec<_> = config
        .probes
        .iter()
        .map(|probe| probe.spec.clone())
        .collect();
    let policy = icr::research::ResearchPolicy {
        authorized_probes,
        budget: icr::research::ResearchBudget {
            max_steps: config.max_steps,
            max_requests: config.max_requests,
            max_probes: config.max_probes,
        },
    };
    let mut run = icr::research::ResearchRun::new(&registry, policy);
    let mut reports = Vec::with_capacity(config.probes.len());
    for probe in &config.probes {
        let response = icr::probe::RecordedResponse {
            status: probe.response.status,
            body: probe.response.body.clone(),
            framing: probe.response.framing.clone(),
        };
        let report = run
            .run_probe(&probe.spec, &response)
            .map_err(|error| error.to_string())?;
        if !report.outcome.is_positive_evidence() {
            return Err(format!(
                "probe {} did not verify: {:?}",
                report.probe, report.outcome
            ));
        }
        reports.push(report);
    }
    run.submit(config.proposal)
        .map_err(|error| error.to_string())?;
    let proposal = run
        .submitted()
        .ok_or_else(|| "research run did not submit its proposal".to_owned())?;
    let result = serde_json::json!({
        "proposal": proposal,
        "reports": reports,
        "spent": run.spent(),
        "evidence_kind": "recorded_fixture_verification",
        "review_status": "pending"
    });
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("creating research output directory: {error}"))?;
    let temporary = output.with_extension("tmp");
    let encoded = serde_json::to_vec_pretty(&result).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, encoded)
        .map_err(|error| format!("writing research output: {error}"))?;
    std::fs::rename(&temporary, output)
        .map_err(|error| format!("committing research output: {error}"))?;
    Ok(())
}
