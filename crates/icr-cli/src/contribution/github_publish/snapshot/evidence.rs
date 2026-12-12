use std::{io::Read, path::Path};

use icr::Registry;

use super::super::{CliError, argument};
use super::EVIDENCE_BUNDLE_LIMIT;

type EvidenceArtifact = (String, Vec<u8>);
type PublishedEvidenceArtifacts = (Vec<EvidenceArtifact>, Vec<u8>);

#[allow(
    clippy::too_many_lines,
    reason = "one pass binds candidate observations to reports and their native evidence"
)]
pub(super) fn evidence_artifacts(
    registry: &Registry,
    bytes: &[u8],
) -> Result<PublishedEvidenceArtifacts, CliError> {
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
    let mut bound_observations = std::collections::BTreeSet::new();
    let mut bound_reports = Vec::new();
    for report in reports {
        let typed_report: icr::probe::LiveProbeReport = serde_json::from_value(report.clone())
            .map_err(|_| argument("candidate evidence report metadata is malformed"))?;
        let Some(observation_id) = bind_report_metadata(&typed_report, &index)? else {
            continue;
        };
        let request_bytes = decode_report_bytes(
            report,
            "request_sha256",
            "request_evidence_base64",
            &mut total,
        )?;
        let response_bytes = decode_report_bytes(
            report,
            "response_sha256",
            "response_evidence_base64",
            &mut total,
        )?;
        if serde_json::to_vec(&typed_report.request)? != request_bytes
            || !response_metadata_matches(&typed_report, &response_bytes)
        {
            return Err(argument(
                "candidate evidence report metadata does not match its native bytes",
            ));
        }
        for (kind, digest, native) in [
            (
                "request",
                typed_report.request_sha256.as_str(),
                request_bytes,
            ),
            (
                "response",
                typed_report.response_sha256.as_str(),
                response_bytes,
            ),
        ] {
            use sha2::{Digest as _, Sha256};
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
        bound_observations.insert(observation_id);
        bound_reports.push(report.clone());
    }
    if bound_observations.len() != index.observations.len() {
        return Err(argument(
            "candidate evidence index contains an observation without a matching report",
        ));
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
    let published_bundle = serde_json::to_vec_pretty(&serde_json::json!({
        "bundle_version": 1,
        "evidence_index": index,
        "raw_observations": bound_reports,
    }))?;
    Ok((artifacts.into_iter().collect(), published_bundle))
}

pub(super) fn read_evidence_bundle(path: &Path) -> Result<Vec<u8>, CliError> {
    let file = std::fs::File::open(path)
        .map_err(|_| argument("candidate evidence bundle is unavailable"))?;
    if file
        .metadata()
        .map_err(|_| argument("candidate evidence bundle size is unavailable"))?
        .len()
        > EVIDENCE_BUNDLE_LIMIT as u64
    {
        return Err(argument("candidate evidence bundle exceeds the size limit"));
    }
    let mut bytes = Vec::new();
    let read_limit = u64::try_from(EVIDENCE_BUNDLE_LIMIT)
        .map_err(|_| argument("candidate evidence bundle limit is invalid"))?
        .checked_add(1)
        .ok_or_else(|| argument("candidate evidence bundle limit overflow"))?;
    file.take(read_limit)
        .read_to_end(&mut bytes)
        .map_err(|_| argument("candidate evidence bundle could not be read"))?;
    if bytes.len() > EVIDENCE_BUNDLE_LIMIT {
        return Err(argument("candidate evidence bundle exceeds the size limit"));
    }
    Ok(bytes)
}

pub(super) fn bind_report_metadata(
    report: &icr::probe::LiveProbeReport,
    index: &icr::evidence::EvidenceIndex,
) -> Result<Option<icr::identity::ObservationId>, CliError> {
    let derived = crate::providers::subq::probe_live::evidence_index(std::slice::from_ref(report))
        .map_err(|_| argument("candidate evidence report metadata is invalid"))?;
    for (id, expected) in derived.observations {
        let Some(actual) = index.observations.get(&id) else {
            continue;
        };
        if actual != &expected
            || derived
                .sources
                .iter()
                .any(|(source_id, source)| index.sources.get(source_id) != Some(source))
            || derived
                .revisions
                .iter()
                .any(|(revision_id, revision)| index.revisions.get(revision_id) != Some(revision))
        {
            return Err(argument(
                "candidate evidence report metadata does not match its indexed observation",
            ));
        }
        return Ok(Some(id));
    }
    Ok(None)
}

fn decode_report_bytes(
    report: &serde_json::Value,
    digest_field: &str,
    bytes_field: &str,
    total: &mut usize,
) -> Result<Vec<u8>, CliError> {
    use base64::Engine as _;
    use sha2::{Digest as _, Sha256};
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
    *total = total
        .checked_add(native.len())
        .ok_or_else(|| argument("candidate evidence byte count overflow"))?;
    if native.len() > 1_048_576 || *total > 32 * 1_048_576 {
        return Err(argument(
            "native evidence exceeds the 32 MiB publication bound",
        ));
    }
    if format!("{:x}", Sha256::digest(&native)) != digest {
        return Err(argument(
            "candidate evidence digest does not match its bytes",
        ));
    }
    Ok(native)
}

fn response_metadata_matches(report: &icr::probe::LiveProbeReport, native: &[u8]) -> bool {
    if report.wire == "subq.docs" {
        return report
            .response
            .get("body_utf8")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|body| body == String::from_utf8_lossy(native));
    }
    if let Some(stream) = report
        .response
        .get("raw_sse")
        .and_then(serde_json::Value::as_str)
    {
        return stream.as_bytes() == native;
    }
    serde_json::from_slice::<serde_json::Value>(native).is_ok_and(|value| value == report.response)
}
