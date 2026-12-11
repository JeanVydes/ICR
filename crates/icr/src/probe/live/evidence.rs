//! Convert live raw observations into canonical evidence records.

use super::{LiveProbeReport, SubqProbeError};
use url::Url;

/// Builds canonical ICR evidence records from direct live responses.
///
/// # Errors
///
/// Returns an error when an identity, digest, timestamp or fixed `SubQ` URL does
/// not satisfy the canonical ICR representation.
pub fn evidence_index(
    reports: &[LiveProbeReport],
) -> Result<crate::evidence::EvidenceIndex, SubqProbeError> {
    let mut index = crate::evidence::EvidenceIndex::default();
    for report in reports {
        record_report(report, &mut index)?;
    }
    Ok(index)
}

fn record_report(
    report: &LiveProbeReport,
    index: &mut crate::evidence::EvidenceIndex,
) -> Result<(), SubqProbeError> {
    use crate::{
        evidence::{
            ObservationRecord, PublisherIdentity, Source, SourceLocation, SourceRevision,
            VerificationScope,
        },
        identity::{ObservationId, ProbeId, SourceId, SourceRevisionId, SurfaceId},
    };
    let (surface_name, endpoint) = if report.endpoint == "/v1/responses" {
        ("subq/responses", norte_types::Endpoint::Responses)
    } else {
        ("subq/chat", norte_types::Endpoint::Inference)
    };
    let source_id: SourceId = format!(
        "subq/api/{}",
        if endpoint == norte_types::Endpoint::Responses {
            "responses"
        } else {
            "chat"
        }
    )
    .parse()
    .map_err(|_| SubqProbeError::Sdk)?;
    let surface: SurfaceId = surface_name.parse().map_err(|_| SubqProbeError::Sdk)?;
    let source = Source {
        id: source_id.clone(),
        publisher: PublisherIdentity {
            name: "SubQ AI".to_owned(),
            url: Some(Url::parse("https://docs.subq.ai").map_err(|_| SubqProbeError::Url)?),
        },
        location: SourceLocation::Api {
            surface: surface.clone(),
            route: endpoint,
        },
    };
    let source_revision: SourceRevisionId = format!("subq/{}", report.response_sha256)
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
            effective_url: Url::parse(&format!("https://api.subq.ai{}", report.endpoint))
                .map_err(|_| SubqProbeError::Url)?,
            upstream_revision: None,
        },
    );
    let observation_id: ObservationId = format!("subq/observation/{}", report.response_sha256)
        .parse()
        .map_err(|_| SubqProbeError::Sdk)?;
    let probe: ProbeId = format!(
        "subq/raw-{}",
        if endpoint == norte_types::Endpoint::Responses {
            "responses"
        } else {
            "chat"
        }
    )
    .parse()
    .map_err(|_| SubqProbeError::Sdk)?;
    index.observations.insert(
        observation_id.clone(),
        ObservationRecord {
            id: observation_id,
            probe,
            target: VerificationScope {
                provider: "subq".parse().map_err(|_| SubqProbeError::Sdk)?,
                model_id: "subq-savant-1.4".parse().map_err(|_| SubqProbeError::Sdk)?,
                surface,
            },
            observed_at,
            assertions: make_assertions(report, endpoint),
            artifacts: vec![
                format!("sha256:{}", report.request_sha256),
                format!("sha256:{}", report.response_sha256),
            ],
        },
    );
    Ok(())
}

fn make_assertions(
    report: &LiveProbeReport,
    endpoint: norte_types::Endpoint,
) -> Vec<crate::evidence::AssertionRecord> {
    use crate::evidence::{AssertionOutcome, AssertionRecord};
    use std::collections::BTreeSet;
    let expected: &[&str] = if endpoint == norte_types::Endpoint::Responses {
        &[
            "response_has_id",
            "model_identity",
            "responses_output_array",
            "responses_completed",
            "usage_accounting",
        ]
    } else {
        &[
            "response_has_id",
            "model_identity",
            "chat_message_shape",
            "finish_reason",
            "usage_accounting",
        ]
    };
    let checks: BTreeSet<&str> = report.checks.iter().map(String::as_str).collect();
    expected
        .iter()
        .map(|name| AssertionRecord {
            id: (*name).to_owned(),
            outcome: if checks.contains(name) {
                AssertionOutcome::Passed
            } else {
                AssertionOutcome::Inconclusive {
                    reason: report.classification.clone(),
                }
            },
        })
        .collect()
}
