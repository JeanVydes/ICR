//! Content-addressed native probe artifacts included in candidate distributions.

use std::collections::BTreeMap;

use sha2::{Digest as _, Sha256};

/// Decodes bounded request/response evidence and verifies its recorded digests.
#[allow(
    clippy::type_complexity,
    reason = "the result pairs native artifact bytes with the compact publication index"
)]
pub(super) fn publication_artifacts(
    reports: &[icr::probe::LiveProbeReport],
) -> Result<(Vec<(String, Vec<u8>)>, Vec<serde_json::Value>), String> {
    use base64::Engine as _;

    let mut artifacts = BTreeMap::<String, Vec<u8>>::new();
    let mut index = Vec::with_capacity(reports.len().saturating_mul(2));
    let mut total = 0_usize;
    for report in reports {
        for (kind, encoded, expected_digest) in [
            (
                "request",
                report.request_evidence_base64.as_str(),
                report.request_sha256.as_str(),
            ),
            (
                "response",
                report.response_evidence_base64.as_str(),
                report.response_sha256.as_str(),
            ),
        ] {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| format!("{} {kind} evidence is not base64", report.probe_id))?;
            total = total
                .checked_add(bytes.len())
                .ok_or_else(|| "native evidence size overflow".to_owned())?;
            if bytes.len() > 1_048_576 || total > 32 * 1_048_576 {
                return Err("native evidence exceeds the 32 MiB candidate bound".to_owned());
            }
            let digest = format!("{:x}", Sha256::digest(&bytes));
            if digest != expected_digest {
                return Err(format!(
                    "{} {kind} evidence digest mismatch",
                    report.probe_id
                ));
            }
            let path = format!("evidence/sha256/{digest}.{kind}.bin");
            if let Some(previous) = artifacts.insert(path.clone(), bytes.clone()) {
                if previous != bytes {
                    return Err("native evidence artifact identity collided".to_owned());
                }
            }
            index.push(serde_json::json!({
                "probe_id": report.probe_id, "scope": report.scope, "kind": kind,
                "sha256": digest, "publication_path": path, "bytes": bytes.len()
            }));
        }
    }
    Ok((artifacts.into_iter().collect(), index))
}
