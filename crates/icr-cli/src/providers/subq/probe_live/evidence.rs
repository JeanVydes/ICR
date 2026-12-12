//! Convert live raw observations into canonical evidence records.

use super::{LiveProbeReport, SubqProbeError};
use sha2::{Digest as _, Sha256};
use url::Url;

mod metadata;

/// Builds canonical ICR evidence records from direct live responses.
///
/// # Errors
///
/// Returns an error when an identity, digest, timestamp or fixed `SubQ` URL does
/// not satisfy the canonical ICR representation.
pub fn evidence_index(
    reports: &[LiveProbeReport],
) -> Result<icr::evidence::EvidenceIndex, SubqProbeError> {
    let mut index = icr::evidence::EvidenceIndex::default();
    for report in reports {
        record_report(report, &mut index)?;
    }
    Ok(index)
}

#[allow(
    clippy::too_many_lines,
    reason = "one observation record is assembled atomically from a single provider report"
)]
fn record_report(
    report: &LiveProbeReport,
    index: &mut icr::evidence::EvidenceIndex,
) -> Result<(), SubqProbeError> {
    use icr::{
        evidence::{
            ObservationRecord, PublisherIdentity, Source, SourceLocation, SourceRevision,
            VerificationScope,
        },
        identity::{ObservationId, ProbeId, SourceId, SourceRevisionId, SurfaceId},
    };
    let documentation = report.wire == "subq.docs";
    let surface_name = if documentation {
        documentation_surface(&report.endpoint)
    } else {
        match report.endpoint.as_str() {
            "/v1/responses" => "subq/responses",
            "/v1/systemone" => "subq/systemone",
            "/v1/files" => "subq/files",
            _ => "subq/chat",
        }
    };
    let route = if documentation {
        None
    } else {
        match report.endpoint.as_str() {
            "/v1/responses" => Some(norte_types::Endpoint::Responses),
            "/v1/systemone" => Some(norte_types::Endpoint::Decision),
            "/v1/files" => None,
            _ => Some(norte_types::Endpoint::Inference),
        }
    };
    let source_id: SourceId = if documentation {
        report.probe_id.parse().map_err(|_| SubqProbeError::Sdk)?
    } else {
        format!("subq/api/{}", surface_name.trim_start_matches("subq/"))
            .parse()
            .map_err(|_| SubqProbeError::Sdk)?
    };
    let surface: SurfaceId = surface_name.parse().map_err(|_| SubqProbeError::Sdk)?;
    let source_url = if documentation {
        let source_url = report
            .response
            .get("source_url")
            .and_then(serde_json::Value::as_str)
            .ok_or(SubqProbeError::Sdk)?;
        let url = Url::parse(source_url).map_err(|_| SubqProbeError::Url)?;
        if url.scheme() != "https" || url.host_str() != Some("docs.subq.ai") {
            return Err(SubqProbeError::Url);
        }
        url
    } else {
        Url::parse("https://docs.subq.ai").map_err(|_| SubqProbeError::Url)?
    };
    let source = Source {
        id: source_id.clone(),
        publisher: PublisherIdentity {
            name: "SubQ AI".to_owned(),
            url: Some(Url::parse("https://docs.subq.ai").map_err(|_| SubqProbeError::Url)?),
        },
        location: match route {
            Some(route) => SourceLocation::Api {
                surface: surface.clone(),
                route,
            },
            None => SourceLocation::Web {
                url: source_url.clone(),
            },
        },
    };
    let revision_identity = stable_identity(&[source_id.as_str(), &report.response_sha256]);
    let source_revision: SourceRevisionId = format!("subq/{revision_identity}")
        .parse()
        .map_err(|_| SubqProbeError::Sdk)?;
    let observed_at: jiff::Timestamp = report
        .observed_at
        .parse()
        .map_err(|_| SubqProbeError::Sdk)?;
    index.sources.insert(source_id.clone(), source);
    index.revisions.insert(
        source_revision.clone(),
        SourceRevision {
            id: source_revision,
            source: source_id,
            retrieved_at: observed_at,
            digest: report
                .response_sha256
                .parse()
                .map_err(|_| SubqProbeError::Sdk)?,
            effective_url: if documentation {
                source_url
            } else {
                Url::parse(&format!("https://api.subq.ai{}", report.endpoint))
                    .map_err(|_| SubqProbeError::Url)?
            },
            upstream_revision: None,
        },
    );
    let observation_identity = stable_identity(&[
        &report.probe_id,
        &report.scope,
        &report.request_sha256,
        &report.response_sha256,
        &report.observed_at,
    ]);
    let observation_id: ObservationId = format!("subq/observation/{observation_identity}")
        .parse()
        .map_err(|_| SubqProbeError::Sdk)?;
    let probe: ProbeId = report.probe_id.parse().map_err(|_| SubqProbeError::Sdk)?;
    index.observations.insert(
        observation_id.clone(),
        ObservationRecord {
            id: observation_id,
            probe,
            target: VerificationScope {
                provider: "subq".parse().map_err(|_| SubqProbeError::Sdk)?,
                model_id: report
                    .model_id
                    .as_deref()
                    .map(str::parse)
                    .transpose()
                    .map_err(|_| SubqProbeError::Sdk)?,
                surface,
            },
            observed_at,
            assertions: {
                let mut assertions = make_assertions(report);
                assertions.push(icr::evidence::AssertionRecord {
                    id: "target_scope_matches_wire".to_owned(),
                    outcome: if scope_matches_wire(report) {
                        icr::evidence::AssertionOutcome::Passed
                    } else {
                        icr::evidence::AssertionOutcome::Failed {
                            reason: "provider, model, surface and wire do not agree".to_owned(),
                        }
                    },
                });
                assertions
            },
            artifacts: vec![
                format!("sha256:{}", report.request_sha256),
                format!("sha256:{}", report.response_sha256),
            ],
        },
    );
    Ok(())
}

fn scope_matches_wire(report: &LiveProbeReport) -> bool {
    let actual = (
        report.endpoint.as_str(),
        report.model_id.as_deref(),
        report.wire.as_str(),
    );
    if report.wire == "subq.docs" {
        return actual.1.is_none()
            && report.scope.starts_with("subq.ai/docs/")
            && report
                .response
                .get("source_url")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|value| {
                    Url::parse(value).is_ok_and(|url| {
                        url.scheme() == "https" && url.host_str() == Some("docs.subq.ai")
                    })
                });
    }
    matches!(
        actual,
        (
            "/v1/chat/completions",
            Some("subq-savant-1.4"),
            "openai.chat"
        ) | ("/v1/responses", Some("subq-savant-1.4"), "openai.responses")
            | ("/v1/systemone", Some("subq-snap-1.3"), "subq.systemone")
            | ("/v1/files", None, "subq.files")
    )
}

fn documentation_surface(endpoint: &str) -> &'static str {
    match endpoint.to_ascii_lowercase().as_str() {
        path if path.contains("responses") => "subq/responses",
        path if path.contains("systemone") || path.contains("system-one") => "subq/systemone",
        path if path.contains("files") => "subq/files",
        _ => "subq/chat",
    }
}

fn make_assertions(report: &LiveProbeReport) -> Vec<icr::evidence::AssertionRecord> {
    use icr::evidence::{AssertionOutcome, AssertionRecord};
    use std::collections::BTreeSet;
    let checks: BTreeSet<&str> = report.checks.iter().map(String::as_str).collect();
    let mut assertions: Vec<_> = report
        .expected_assertions
        .iter()
        .map(|name| AssertionRecord {
            id: name.clone(),
            outcome: if checks.contains(name.as_str()) {
                AssertionOutcome::Passed
            } else if matches!(
                report.classification.as_str(),
                "observed_unexpected_contract" | "observed_unsupported_parameter"
            ) {
                AssertionOutcome::Failed {
                    reason: if report.classification == "observed_unsupported_parameter" {
                        format!(
                            "the valid request was explicitly rejected for this parameter: {name}"
                        )
                    } else {
                        format!("the live response did not satisfy assertion {name}")
                    },
                }
            } else {
                AssertionOutcome::Inconclusive {
                    reason: report.classification.clone(),
                }
            },
        })
        .collect();
    assertions.extend(metadata::metadata_assertions(report));
    assertions
}

fn stable_identity(parts: &[&str]) -> String {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    format!("{:x}", digest.finalize())
}

#[cfg(test)]
mod tests;
