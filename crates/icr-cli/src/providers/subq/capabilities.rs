//! Candidate capabilities derived from passed raw observations only.

use std::collections::BTreeMap;

use icr::{
    evidence::{AssertionOutcome, EvidenceIndex, EvidenceRef, EvidenceRefs},
    identity::{OfferingId, SurfaceId},
    integration::{
        EntityRef, ExpectedState, Mutation, PropertyPointer, PropertyRef, ProposalPayload,
        ProposedChange,
    },
    knowledge::{Claim, Knowledge},
    records::{ApiSurface, Offering, OfferingBinding},
};
use norte_core::WireFamily;
use norte_types::Endpoint;

mod generation;

pub(super) fn candidate_evidence(
    base: &icr::Registry,
    evidence: &EvidenceIndex,
    reports: &[icr::probe::LiveProbeReport],
) -> Result<EvidenceIndex, String> {
    let mut selected = base.evidence().clone();
    let mut supported_surfaces: std::collections::BTreeSet<_> =
        base.surfaces().keys().cloned().collect();
    for report in reports {
        if surface_observation(report, evidence)?.is_some() {
            let report_evidence =
                super::probe_live::evidence_index(std::slice::from_ref(report))
                    .map_err(|error| format!("candidate evidence conversion failed: {error:?}"))?;
            let observation = report_evidence
                .observations
                .values()
                .next()
                .ok_or_else(|| "report evidence omitted its observation".to_owned())?;
            supported_surfaces.insert(observation.target.surface.clone());
        }
    }
    for report in reports {
        let report_evidence = super::probe_live::evidence_index(std::slice::from_ref(report))
            .map_err(|error| format!("candidate evidence conversion failed: {error:?}"))?;
        let observation = report_evidence
            .observations
            .values()
            .next()
            .ok_or_else(|| "report evidence omitted its observation".to_owned())?;
        if supported_surfaces.contains(&observation.target.surface) {
            selected.sources.extend(report_evidence.sources);
            selected.revisions.extend(report_evidence.revisions);
            selected.observations.extend(report_evidence.observations);
        }
    }
    Ok(selected)
}

/// Adds surfaces and generation contracts whose supporting assertions passed.
pub(super) fn append_observed_records(
    changes: &mut Vec<ProposedChange>,
    base: &serde_json::Value,
    evidence: &EvidenceIndex,
    reports: &[icr::probe::LiveProbeReport],
) -> Result<(), String> {
    let mut surfaces = BTreeMap::<SurfaceId, ApiSurface>::new();
    for report in reports {
        let Some((surface, route, route_value, assertions)) =
            surface_observation(report, evidence)?
        else {
            continue;
        };
        let entry = surfaces
            .entry(surface.id.clone())
            .or_insert_with(|| surface.clone());
        if surface_scoped_observation(report, evidence) {
            if let Some(route) = route {
                if let Some(reference) = passing_evidence(report, evidence, assertions) {
                    entry.routes.insert(
                        route,
                        Knowledge::Established(Claim::new(route_value.to_owned(), reference)),
                    );
                }
            }
        }
    }
    for surface in surfaces.into_values() {
        add_record_if_missing(
            base,
            changes,
            EntityRef::Surface(surface.id.clone()),
            &surface,
        )?;
    }
    let contracts = generation::generation_contracts(reports, evidence)?;
    let mut offerings = BTreeMap::<OfferingId, Offering>::new();
    for contract in &contracts {
        let model_ids = generation::bound_model_ids(contract, reports, evidence);
        for model_id in model_ids {
            let offering_id: OfferingId = format!("subq/{model_id}")
                .parse()
                .map_err(|_| "invalid SubQ offering identity".to_owned())?;
            let offering = offerings.entry(offering_id.clone()).or_insert(Offering {
                id: offering_id,
                provider: "subq"
                    .parse()
                    .map_err(|_| "invalid SubQ provider identity".to_owned())?,
                model: Knowledge::Unknown,
                bindings: Vec::new(),
                lifecycle: Knowledge::Unknown,
            });
            let binding = OfferingBinding {
                surface: contract.surface.clone(),
                model_id,
                contract: contract.id.clone(),
            };
            if !offering.bindings.contains(&binding) {
                offering.bindings.push(binding);
            }
        }
    }
    for (offering_id, offering) in offerings {
        add_record_if_missing(base, changes, EntityRef::Offering(offering_id), &offering)?;
    }
    for contract in contracts {
        add_record_if_missing(
            base,
            changes,
            EntityRef::Contract(contract.id.clone()),
            &contract,
        )?;
    }
    Ok(())
}

fn surface_scoped_observation(
    report: &icr::probe::LiveProbeReport,
    evidence: &EvidenceIndex,
) -> bool {
    evidence.observations.values().any(|observation| {
        observation.probe.as_str() == report.probe_id && observation.target.model_id.is_none()
    })
}

#[allow(
    clippy::type_complexity,
    reason = "the tuple carries one validated wire observation into candidate assembly"
)]
fn surface_observation(
    report: &icr::probe::LiveProbeReport,
    evidence: &EvidenceIndex,
) -> Result<
    Option<(
        ApiSurface,
        Option<Endpoint>,
        &'static str,
        &'static [&'static str],
    )>,
    String,
> {
    let (surface_id, endpoint, route, required, wire) = match report.endpoint.as_str() {
        "/v1/chat/completions" => (
            "subq/chat",
            Some(Endpoint::Inference),
            "chat/completions",
            &["chat_message_shape"][..],
            "openai.chat",
        ),
        "/v1/responses" => (
            "subq/responses",
            Some(Endpoint::Responses),
            "responses",
            &["responses_output_array", "responses_completed"][..],
            "openai.responses",
        ),
        "/v1/systemone" => (
            "subq/systemone",
            Some(Endpoint::Decision),
            "systemone",
            &["named_choice"][..],
            "subq.systemone",
        ),
        "/v1/files" => ("subq/files", None, "", &["file_deleted"][..], "subq.files"),
        _ => return Ok(None),
    };
    if passing_evidence(report, evidence, required).is_none() {
        return Ok(None);
    }
    let surface: SurfaceId = surface_id
        .parse()
        .map_err(|_| "invalid SubQ surface identity".to_owned())?;
    let wire =
        WireFamily::new(wire.to_owned()).map_err(|_| "invalid SubQ wire family".to_owned())?;
    Ok(Some((
        ApiSurface {
            id: surface,
            provider: "subq"
                .parse()
                .map_err(|_| "invalid SubQ provider identity".to_owned())?,
            wire,
            base_url: Knowledge::Unknown,
            routes: BTreeMap::new(),
        },
        endpoint,
        route,
        required,
    )))
}

fn passing_evidence(
    report: &icr::probe::LiveProbeReport,
    evidence: &EvidenceIndex,
    assertion_ids: &[&str],
) -> Option<EvidenceRefs> {
    let request_artifact = format!("sha256:{}", report.request_sha256);
    let response_artifact = format!("sha256:{}", report.response_sha256);
    let observation = evidence.observations.values().find(|observation| {
        observation.probe.as_str() == report.probe_id
            && observation.artifacts.contains(&request_artifact)
            && observation.artifacts.contains(&response_artifact)
    })?;
    if !observation.assertions.iter().any(|assertion| {
        assertion.id == "target_scope_matches_wire"
            && matches!(&assertion.outcome, AssertionOutcome::Passed)
    }) {
        return None;
    }
    let observation_id = observation.id.clone();
    let references = assertion_ids.iter().map(|assertion_id| {
        let assertion = observation
            .assertions
            .iter()
            .find(|assertion| assertion.id == *assertion_id)?;
        matches!(&assertion.outcome, AssertionOutcome::Passed).then(|| EvidenceRef::Observation {
            observation: observation_id.clone(),
            assertion: (*assertion_id).to_owned(),
        })
    });
    let references = references.collect::<Option<Vec<_>>>()?;
    EvidenceRefs::new(references).ok()
}

fn add_record_if_missing<T: serde::Serialize>(
    base: &serde_json::Value,
    changes: &mut Vec<ProposedChange>,
    entity: EntityRef,
    value: &T,
) -> Result<(), String> {
    let encoded = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let existing = entity
        .segments()
        .iter()
        .try_fold(base, |document, segment| document.as_object()?.get(segment));
    if let Some(existing) = existing {
        if existing == &encoded {
            return Ok(());
        }
        return Err(format!(
            "existing {} conflicts with live research",
            entity.address()
        ));
    }
    changes.push(ProposedChange {
        target: PropertyRef::new(
            entity,
            PropertyPointer::parse("").map_err(|_| "invalid root pointer".to_owned())?,
        ),
        expected: ExpectedState::Absent,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(encoded).map_err(|error| error.to_string())?,
        },
    });
    Ok(())
}
