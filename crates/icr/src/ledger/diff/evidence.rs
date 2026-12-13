//! Comparing evidence records: sources, captured revisions and observations.
//!
//! The Registry's `evidence` field is one object with three keyed collections,
//! so each collection is compared by identity key. Observations are compared by
//! assertion identifier, because an observation is an immutable record whose
//! assertions are an unordered set.

use std::collections::BTreeMap;

use crate::{
    canonical::CanonicalError,
    evidence::{AssertionRecord, EvidenceIndex, ObservationRecord, Source, SourceRevision},
    integration::EntityRef,
};

use super::{
    ChangeAddress, SemanticChange,
    sink::{ChangeSink, render},
};

/// Compares two evidence indexes.
pub(super) fn compare(
    before: &EvidenceIndex,
    after: &EvidenceIndex,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_sources(&before.sources, &after.sources, sink)?;
    compare_revisions(&before.revisions, &after.revisions, sink)?;
    compare_observations(&before.observations, &after.observations, sink)?;
    Ok(())
}

/// Compares the sources by identity.
fn compare_sources(
    before: &BTreeMap<crate::identity::SourceId, Source>,
    after: &BTreeMap<crate::identity::SourceId, Source>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, source) in after {
        let address = ChangeAddress::entity(EntityRef::Source(id.clone()));
        match before.get(id) {
            Some(previous) => {
                compare_field(
                    &address,
                    "publisher",
                    &previous.publisher,
                    &source.publisher,
                    sink,
                )?;
                compare_field(
                    &address,
                    "location",
                    &previous.location,
                    &source.location,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Source(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares the captured source revisions by identity.
fn compare_revisions(
    before: &BTreeMap<crate::identity::SourceRevisionId, SourceRevision>,
    after: &BTreeMap<crate::identity::SourceRevisionId, SourceRevision>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, revision) in after {
        let address = ChangeAddress::entity(EntityRef::SourceRevision(id.clone()));
        match before.get(id) {
            Some(previous) => compare_revision(&address, previous, revision, sink)?,
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::SourceRevision(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares one source revision's fields.
fn compare_revision(
    address: &ChangeAddress,
    before: &SourceRevision,
    after: &SourceRevision,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_field(address, "source", &before.source, &after.source, sink)?;
    compare_field(
        address,
        "retrieved_at",
        &before.retrieved_at,
        &after.retrieved_at,
        sink,
    )?;
    compare_field(address, "digest", &before.digest, &after.digest, sink)?;
    compare_field(
        address,
        "effective_url",
        &before.effective_url,
        &after.effective_url,
        sink,
    )?;
    compare_field(
        address,
        "upstream_revision",
        &before.upstream_revision,
        &after.upstream_revision,
        sink,
    )
}

/// Compares the observations by identity, and their assertions by id.
fn compare_observations(
    before: &BTreeMap<crate::identity::ObservationId, ObservationRecord>,
    after: &BTreeMap<crate::identity::ObservationId, ObservationRecord>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, observation) in after {
        let address = ChangeAddress::entity(EntityRef::Observation(id.clone()));
        match before.get(id) {
            Some(previous) => compare_observation(&address, previous, observation, sink)?,
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Observation(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares one observation: its fields, then its assertions by identifier.
fn compare_observation(
    address: &ChangeAddress,
    before: &ObservationRecord,
    after: &ObservationRecord,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_field(address, "probe", &before.probe, &after.probe, sink)?;
    compare_field(address, "target", &before.target, &after.target, sink)?;
    compare_field(
        address,
        "observed_at",
        &before.observed_at,
        &after.observed_at,
        sink,
    )?;
    compare_field(
        address,
        "artifacts",
        &before.artifacts,
        &after.artifacts,
        sink,
    )?;
    let before = index_assertions(&before.assertions);
    let after_index = index_assertions(&after.assertions);
    for (id, assertion) in &after_index {
        let target = address.with_segments(&["assertions", id]);
        match before.get(id) {
            Some(previous) if previous.outcome != assertion.outcome => {
                sink.push(SemanticChange::ObservationAssertionChanged {
                    target,
                    assertion: id.clone(),
                    before: Some(render(&previous.outcome)?),
                    after: Some(render(&assertion.outcome)?),
                });
            }
            Some(_) => {}
            None => sink.push(SemanticChange::ObservationAssertionChanged {
                target,
                assertion: id.clone(),
                before: None,
                after: Some(render(&assertion.outcome)?),
            }),
        }
    }
    for (id, assertion) in &before {
        if !after_index.contains_key(id) {
            sink.push(SemanticChange::ObservationAssertionChanged {
                target: address.with_segments(&["assertions", id]),
                assertion: id.clone(),
                before: Some(render(&assertion.outcome)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// Assertion records keyed by their identifier.
fn index_assertions(assertions: &[AssertionRecord]) -> BTreeMap<String, &AssertionRecord> {
    assertions
        .iter()
        .map(|assertion| (assertion.id.clone(), assertion))
        .collect()
}

/// Reports a field that changed, appeared or disappeared.
pub(super) fn compare_field<T: serde::Serialize + PartialEq>(
    address: &ChangeAddress,
    segment: &str,
    before: &T,
    after: &T,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    if before != after {
        sink.push(SemanticChange::ValueChanged {
            target: address.with_segments(&[segment]),
            before: Some(render(before)?),
            after: Some(render(after)?),
        });
    }
    Ok(())
}
