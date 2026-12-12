//! Checking evidence references against the evidence a dataset contains.
//!
//! Two different questions are answered here:
//!
//! - Does the reference resolve? A source revision, observation and assertion
//!   must exist.
//! - Does it actually support the claim? A machine-checkable mismatch, such as
//!   citing an assertion that failed, is rejected. General semantic
//!   entailment is not decidable here; it belongs to independent review.

use std::collections::BTreeSet;

use crate::{
    evidence::{AssertionOutcome, EvidenceIndex},
    knowledge::Knowledge,
    records::OfferingBinding,
    registry::RegistryError,
};

/// Provider, model and surface scopes in which an observation may support a
/// claim. `model_id: None` is reserved for claims about an entire API surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EvidenceScope {
    provider: norte_core::ProviderId,
    surface: crate::identity::SurfaceId,
    model_id: Option<norte_core::ModelId>,
}

impl EvidenceScope {
    pub(super) fn for_binding(
        provider: &norte_core::ProviderId,
        binding: &OfferingBinding,
    ) -> Self {
        Self {
            provider: provider.clone(),
            surface: binding.surface.clone(),
            model_id: Some(binding.model_id.clone()),
        }
    }

    pub(super) fn for_surface(
        provider: &norte_core::ProviderId,
        surface: &crate::identity::SurfaceId,
    ) -> Self {
        Self {
            provider: provider.clone(),
            surface: surface.clone(),
            model_id: None,
        }
    }

    fn describe(&self) -> String {
        match &self.model_id {
            Some(model) => format!("{}/{}/{}", self.provider, model, self.surface),
            None => format!("{}/any-model/{}", self.provider, self.surface),
        }
    }
}

/// Checks that observations cited by a knowledge value apply to its provider,
/// model and surface scope. Source-document citations remain generic because
/// their applicability is assessed by independent review.
pub(super) fn check_knowledge_evidence_scope<T>(
    knowledge: &Knowledge<T>,
    index: &EvidenceIndex,
    context: &str,
    scopes: &[EvidenceScope],
) -> Result<(), RegistryError> {
    match knowledge {
        Knowledge::Unknown => Ok(()),
        Knowledge::Established(claim) => {
            check_evidence_scope(claim.evidence(), index, context, scopes)
        }
        Knowledge::Disputed(dispute) => dispute.entries().iter().try_for_each(|alternative| {
            check_evidence_scope(alternative.evidence(), index, context, scopes)
        }),
    }
}

/// Checks each observation reference against at least one applicable scope.
pub(super) fn check_evidence_scope(
    references: &crate::evidence::EvidenceRefs,
    index: &EvidenceIndex,
    context: &str,
    scopes: &[EvidenceScope],
) -> Result<(), RegistryError> {
    for reference in references.iter() {
        let crate::evidence::EvidenceRef::Observation { observation, .. } = reference else {
            continue;
        };
        let Some(record) = index.observations.get(observation) else {
            // The ordinary evidence pass reports the missing reference.
            continue;
        };
        let target = &record.target;
        let matches = scopes.iter().any(|scope| {
            scope.provider == target.provider
                && scope.surface == target.surface
                && target.model_id.as_ref() == scope.model_id.as_ref()
        });
        if !matches {
            return Err(RegistryError::EvidenceScopeMismatch {
                from: context.to_owned(),
                observation: observation.clone(),
                expected: scopes.iter().map(EvidenceScope::describe).collect(),
                actual: format!(
                    "{}/{}/{}",
                    target.provider,
                    target
                        .model_id
                        .as_ref()
                        .map_or_else(|| "unspecified-model".to_owned(), ToString::to_string),
                    target.surface
                ),
            });
        }
    }
    Ok(())
}

/// Checks that every source revision names an existing source, every
/// observation records unique assertion identifiers, and every index key
/// matches its record.
pub(super) fn check_evidence_index(evidence: &EvidenceIndex) -> Result<(), RegistryError> {
    for revision in evidence.revisions.values() {
        if !evidence.sources.contains_key(&revision.source) {
            return Err(RegistryError::MissingSource {
                revision: revision.id.clone(),
                source_id: revision.source.to_string(),
            });
        }
    }
    for observation in evidence.observations.values() {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for assertion in &observation.assertions {
            if assertion.id.trim().is_empty() {
                return Err(RegistryError::EmptyAssertion {
                    observation: observation.id.clone(),
                });
            }
            // A duplicate identifier makes every reference to it ambiguous.
            if !seen.insert(assertion.id.as_str()) {
                return Err(RegistryError::DuplicateAssertion {
                    observation: observation.id.clone(),
                    assertion: assertion.id.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Checks that every observation targets a provider and surface the dataset
/// contains.
///
/// An observation of one API surface must not silently become evidence for
/// another, so its target is a real record rather than a free string.
pub(super) fn check_observation_targets(
    evidence: &EvidenceIndex,
    providers: &crate::registry::ProviderIndex,
    surfaces: &crate::registry::SurfaceIndex,
) -> Result<(), RegistryError> {
    for observation in evidence.observations.values() {
        if !providers.contains_key(&observation.target.provider) {
            return Err(RegistryError::MissingObservationTarget {
                observation: observation.id.clone(),
                to: format!("provider {}", observation.target.provider),
            });
        }
        if !surfaces.contains_key(&observation.target.surface) {
            return Err(RegistryError::MissingObservationTarget {
                observation: observation.id.clone(),
                to: format!("surface {}", observation.target.surface),
            });
        }
    }
    Ok(())
}

/// Checks the evidence of every established or disputed alternative.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist, and [`RegistryError::UnsupportedEvidence`] for one that
/// resolves to an assertion which did not pass.
pub fn check_knowledge_evidence<T>(
    knowledge: &Knowledge<T>,
    index: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match knowledge {
        Knowledge::Unknown => Ok(()),
        Knowledge::Established(claim) => check_evidence(claim.evidence(), index, context),
        Knowledge::Disputed(dispute) => dispute
            .entries()
            .iter()
            .try_for_each(|alternative| check_evidence(alternative.evidence(), index, context)),
    }
}

/// Checks one evidence reference against the evidence the dataset contains.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] when the referenced source
/// revision or observation, or the named assertion inside an observation, does
/// not exist, and [`RegistryError::UnsupportedEvidence`] when the assertion
/// exists but did not pass.
pub fn check_evidence_ref(
    reference: &crate::evidence::EvidenceRef,
    evidence: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match reference {
        crate::evidence::EvidenceRef::Source { revision, .. } => {
            if evidence.revisions.contains_key(revision) {
                Ok(())
            } else {
                Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("source revision {revision}"),
                })
            }
        }
        crate::evidence::EvidenceRef::Observation {
            observation,
            assertion,
        } => {
            let Some(record) = evidence.observations.get(observation) else {
                return Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("observation {observation}"),
                });
            };
            let Some(recorded) = record
                .assertions
                .iter()
                .find(|recorded| &recorded.id == assertion)
            else {
                return Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("assertion {assertion} of observation {observation}"),
                });
            };
            // Only a passed assertion is positive evidence. An inconclusive,
            // failed or skipped one is recorded, but it does not support a
            // claim: citing it would turn a negative or absent result into
            // apparent support.
            match &recorded.outcome {
                AssertionOutcome::Passed => Ok(()),
                outcome => Err(RegistryError::UnsupportedEvidence {
                    from: context.to_owned(),
                    to: format!("assertion {assertion} of observation {observation}"),
                    outcome: outcome_name(outcome).to_owned(),
                }),
            }
        }
    }
}

/// The recorded name of an assertion outcome.
fn outcome_name(outcome: &AssertionOutcome) -> &'static str {
    match outcome {
        AssertionOutcome::Passed => "passed",
        AssertionOutcome::Inconclusive { .. } => "inconclusive",
        AssertionOutcome::Failed { .. } => "failed",
        AssertionOutcome::Skipped { .. } => "skipped",
    }
}

/// Checks every evidence reference of a claim's evidence.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist, and [`RegistryError::UnsupportedEvidence`] for one that
/// resolves to an assertion which did not pass.
pub fn check_evidence(
    evidence: &crate::evidence::EvidenceRefs,
    index: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    evidence
        .iter()
        .try_for_each(|reference| check_evidence_ref(reference, index, context))
}
