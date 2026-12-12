//! SubQ-specific evidence mapping into the provider-neutral proposal model.

use icr::{
    Registry,
    evidence::EvidenceIndex,
    identity::RevisionId,
    integration::{
        EntityRef, ExpectedState, Mutation, PropertyPointer, PropertyRef, Proposal, ProposalId,
        ProposalOrigin, ProposalPayload, ProposedChange,
    },
    knowledge::Knowledge,
    records::{Documentation, Provider},
};

pub(crate) struct SubqProposalBuilder;

impl crate::research_candidate::ProposalBuilder for SubqProposalBuilder {
    fn build_proposal(
        &self,
        base: &Registry,
        revision: &RevisionId,
        run_id: &str,
        evidence: &EvidenceIndex,
        reports: &[icr::probe::LiveProbeReport],
    ) -> Result<Proposal, String> {
        let candidate_evidence = super::capabilities::candidate_evidence(base, evidence, reports)?;
        let evidence = &candidate_evidence;
        let provider_id: norte_core::ProviderId = "subq"
            .parse()
            .map_err(|_| "invalid SubQ provider identity".to_owned())?;
        let mut changes = Vec::new();
        let base_value = serde_json::to_value(base).map_err(|error| error.to_string())?;
        let provider = Provider {
            id: provider_id.clone(),
            name: "SubQ AI".to_owned(),
            website: Some(
                "https://subq.ai"
                    .parse()
                    .map_err(|_| "invalid SubQ website".to_owned())?,
            ),
            documentation: Documentation {
                sources: evidence.sources.keys().cloned().collect(),
            },
            lifecycle: Knowledge::Unknown,
        };
        add_record_if_missing(
            &base_value,
            &mut changes,
            EntityRef::Provider(provider_id),
            &provider,
        )?;

        super::capabilities::append_observed_records(&mut changes, &base_value, evidence, reports)?;
        for source in evidence.sources.values() {
            add_record_if_missing(
                &base_value,
                &mut changes,
                EntityRef::Source(source.id.clone()),
                source,
            )?;
        }
        for source_revision in evidence.revisions.values() {
            add_record_if_missing(
                &base_value,
                &mut changes,
                EntityRef::SourceRevision(source_revision.id.clone()),
                source_revision,
            )?;
        }
        for observation in evidence.observations.values() {
            add_record_if_missing(
                &base_value,
                &mut changes,
                EntityRef::Observation(observation.id.clone()),
                observation,
            )?;
        }

        let suffix =
            icr::canonical::canonical_digest(&serde_json::Value::String(run_id.to_owned()))
                .map_err(|error| error.to_string())?
                .to_hex();
        let suffix = suffix
            .get(..16)
            .ok_or_else(|| "could not create proposal identity".to_owned())?;
        Ok(Proposal {
            schema_version: icr::integration::PROPOSAL_SCHEMA_VERSION.to_owned(),
            id: ProposalId::new(format!("subq-{suffix}"))
                .map_err(|_| "could not create proposal identity".to_owned())?,
            base: revision.clone(),
            origin: ProposalOrigin::Research {
                agent: "icr-subq-live-probe".to_owned(),
                run: run_id.to_owned(),
            },
            created_at: jiff::Timestamp::now(),
            changes,
        })
    }

    fn build_phases(
        &self,
        base: &Registry,
        revision: &RevisionId,
        run_id: &str,
        evidence: &EvidenceIndex,
        reports: &[icr::probe::LiveProbeReport],
    ) -> Result<Vec<Proposal>, String> {
        let mut structural = self.build_proposal(base, revision, run_id, evidence, reports)?;
        let mut semantic_changes = Vec::new();
        for change in &mut structural.changes {
            let Mutation::Set { payload } = &change.mutation else {
                continue;
            };
            if !matches!(&change.expected, ExpectedState::Absent)
                || !change.target.pointer.segments().is_empty()
            {
                continue;
            }
            let mut value = payload.as_value().clone();
            let mut path = Vec::new();
            split_established_knowledge(
                &mut value,
                &change.target.entity,
                &mut path,
                &mut semantic_changes,
            )?;
            change.mutation = Mutation::Set {
                payload: ProposalPayload::new(value).map_err(|error| error.to_string())?,
            };
        }
        if semantic_changes.is_empty() {
            return Ok(vec![structural]);
        }
        let knowledge_id = ProposalId::new(format!("{}-knowledge", structural.id))
            .map_err(|_| "could not create semantic proposal identity".to_owned())?;
        structural.id = ProposalId::new(format!("{}-structure", structural.id))
            .map_err(|_| "could not create structural proposal identity".to_owned())?;
        let semantic = Proposal {
            schema_version: structural.schema_version.clone(),
            id: knowledge_id,
            base: structural.base.clone(),
            origin: structural.origin.clone(),
            created_at: structural.created_at,
            changes: semantic_changes,
        };
        Ok(vec![structural, semantic])
    }
}

#[cfg(test)]
mod tests;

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
        .try_fold(base, |value, segment| value.as_object()?.get(segment));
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

/// Replaces newly created established knowledge with `Unknown` and records a
/// guarded semantic transition that can run after the containing record exists.
fn split_established_knowledge(
    value: &mut serde_json::Value,
    entity: &EntityRef,
    path: &mut Vec<String>,
    semantic_changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if value.get("state").and_then(serde_json::Value::as_str) == Some("established") {
        let claim_value = value
            .get("value")
            .cloned()
            .ok_or_else(|| "established knowledge has no value".to_owned())?;
        let evidence: icr::evidence::EvidenceRefs = serde_json::from_value(
            value
                .get("evidence")
                .cloned()
                .ok_or_else(|| "established knowledge has no evidence".to_owned())?,
        )
        .map_err(|error| format!("invalid knowledge evidence: {error}"))?;
        let unknown = serde_json::json!({"state":"unknown"});
        let digest =
            icr::canonical::canonical_digest(&unknown).map_err(|error| error.to_string())?;
        let segments: Vec<&str> = path.iter().map(String::as_str).collect();
        semantic_changes.push(ProposedChange {
            target: PropertyRef::new(entity.clone(), PropertyPointer::from_segments(&segments)),
            expected: ExpectedState::Present { digest },
            mutation: Mutation::Establish {
                payload: ProposalPayload::new(claim_value).map_err(|error| error.to_string())?,
                evidence,
            },
        });
        *value = unknown;
        return Ok(());
    }
    match value {
        serde_json::Value::Object(fields) => {
            for (key, child) in fields {
                path.push(key.clone());
                split_established_knowledge(child, entity, path, semantic_changes)?;
                path.pop();
            }
        }
        serde_json::Value::Array(items) => {
            for (index, child) in items.iter_mut().enumerate() {
                path.push(index.to_string());
                split_established_knowledge(child, entity, path, semantic_changes)?;
                path.pop();
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
    Ok(())
}
