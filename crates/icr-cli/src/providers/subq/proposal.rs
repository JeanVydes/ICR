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
