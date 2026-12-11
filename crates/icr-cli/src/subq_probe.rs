//! Secure CLI composition for the authorized `SubQ` probe campaign.

use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct ProbeEvidenceBundle {
    raw_observations: [icr::probe::LiveProbeReport; 2],
    norte_sdk_probe: icr::probe::SdkProbeReport,
    evidence_index: icr::evidence::EvidenceIndex,
}

/// Reads only the `SubQ` secret and prints sanitized raw and SDK probe evidence.
pub fn execute(path: &Path, output: &Path) -> Result<(), String> {
    let raw = std::fs::read(path).map_err(|_| "could not read credential store".to_owned())?;
    let document: serde_json::Value = serde_json::from_slice(&raw)
        .map_err(|_| "credential store is not valid JSON".to_owned())?;
    let token = document
        .get("subq")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "credential store has no SubQ string credential".to_owned())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize probe runtime".to_owned())?;
    let result = runtime
        .block_on(async {
            let chat = icr::probe::probe_subq_chat(token).await?;
            let responses = icr::probe::probe_subq_responses(token).await?;
            let sdk = icr::probe::probe_subq_norte_chat(token).await?;
            let raw = [chat, responses];
            let evidence = icr::probe::evidence_index(&raw)?;
            Ok::<_, icr::probe::SubqProbeError>((raw, sdk, evidence))
        })
        .map_err(|_| "SubQ probe failed; no credential or provider body was logged".to_owned())?;
    let bundle = ProbeEvidenceBundle {
        raw_observations: result.0,
        norte_sdk_probe: result.1,
        evidence_index: result.2,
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
