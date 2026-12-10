//! Cross-entity validation of a parsed dataset.

use std::collections::BTreeSet;

use crate::{
    evidence::EvidenceIndex,
    identity::{ModelKey, OfferingId, SurfaceId},
    knowledge::Knowledge,
    records::Offering,
    registry::{ModelIndex, OfferingIndex, ProviderIndex, Registry, RegistryError, SurfaceIndex},
};

/// Validates parsed records as one coherent graph.
pub(super) fn validate(
    providers: ProviderIndex,
    models: ModelIndex,
    offerings: OfferingIndex,
    surfaces: SurfaceIndex,
    evidence: EvidenceIndex,
) -> Result<Registry, RegistryError> {
    check_keys(&providers, &models, &surfaces, &evidence)?;
    for (id, offering) in &offerings {
        validate_offering(id, offering, &providers, &models, &surfaces, &evidence)?;
    }
    check_provider_references(&providers, &surfaces, &evidence)?;
    check_evidence_index(&evidence)?;
    for (key, model) in &models {
        check_knowledge_evidence(
            &model.lifecycle,
            &evidence,
            &format!("model {key} lifecycle"),
        )?;
    }
    for (id, provider) in &providers {
        check_knowledge_evidence(
            &provider.lifecycle,
            &evidence,
            &format!("provider {id} lifecycle"),
        )?;
    }
    for (id, surface) in &surfaces {
        check_knowledge_evidence(
            &surface.base_url,
            &evidence,
            &format!("surface {id} base url"),
        )?;
        for (endpoint, route) in &surface.routes {
            check_knowledge_evidence(
                route,
                &evidence,
                &format!("surface {id} route {}", endpoint.as_str()),
            )?;
        }
    }
    Ok(Registry::from_validated(
        providers, models, offerings, surfaces, evidence,
    ))
}

/// Checks that every record's identity field agrees with its location.
fn check_keys(
    providers: &ProviderIndex,
    models: &ModelIndex,
    surfaces: &SurfaceIndex,
    evidence: &EvidenceIndex,
) -> Result<(), RegistryError> {
    for (key, provider) in providers {
        if key != &provider.id {
            return Err(RegistryError::KeyMismatch {
                path: format!("providers/{key}"),
                declared: provider.id.to_string(),
            });
        }
    }
    for (key, model) in models {
        if key != &model.key {
            return Err(RegistryError::KeyMismatch {
                path: format!("models/{key}"),
                declared: model.key.to_string(),
            });
        }
    }
    for (id, surface) in surfaces {
        if id != &surface.id {
            return Err(RegistryError::KeyMismatch {
                path: format!("surfaces/{id}"),
                declared: surface.id.to_string(),
            });
        }
    }
    for (id, revision) in &evidence.revisions {
        if id != &revision.id {
            return Err(RegistryError::EvidenceKeyMismatch {
                path: format!("evidence revisions/{id}"),
                declared: revision.id.to_string(),
            });
        }
    }
    for (id, observation) in &evidence.observations {
        if id != &observation.id {
            return Err(RegistryError::EvidenceKeyMismatch {
                path: format!("evidence observations/{id}"),
                declared: observation.id.to_string(),
            });
        }
    }
    Ok(())
}

/// Checks one offering and its bindings.
///
/// # Errors
///
/// Returns a [`RegistryError`] when the offering's identity, provider, model
/// reference or surface bindings are invalid.
pub fn validate_offering(
    id: &OfferingId,
    offering: &Offering,
    providers: &ProviderIndex,
    models: &ModelIndex,
    surfaces: &SurfaceIndex,
    evidence: &EvidenceIndex,
) -> Result<(), RegistryError> {
    if id != &offering.id {
        return Err(RegistryError::KeyMismatch {
            path: format!("offerings/{id}"),
            declared: offering.id.to_string(),
        });
    }
    if !providers.contains_key(&offering.provider) {
        return Err(RegistryError::MissingReference {
            from: format!("offering {id}"),
            to: format!("provider {}", offering.provider),
        });
    }
    check_model_knowledge(&offering.model, models, &format!("offering {id} model"))?;
    check_knowledge_evidence(&offering.model, evidence, &format!("offering {id} model"))?;
    check_knowledge_evidence(
        &offering.lifecycle,
        evidence,
        &format!("offering {id} lifecycle"),
    )?;
    if offering.bindings.is_empty() {
        return Err(RegistryError::UnboundOffering {
            offering: id.clone(),
        });
    }
    let mut bound: BTreeSet<&SurfaceId> = BTreeSet::new();
    for binding in &offering.bindings {
        let Some(surface) = surfaces.get(&binding.surface) else {
            return Err(RegistryError::MissingReference {
                from: format!("offering {id}"),
                to: format!("surface {}", binding.surface),
            });
        };
        if surface.provider != offering.provider {
            return Err(RegistryError::ProviderMismatch {
                offering: id.clone(),
                surface: binding.surface.clone(),
                offering_provider: offering.provider.to_string(),
                surface_provider: surface.provider.to_string(),
            });
        }
        if !bound.insert(&binding.surface) {
            return Err(RegistryError::DuplicateBinding {
                offering: id.clone(),
                surface: binding.surface.clone(),
            });
        }
    }
    Ok(())
}

/// Checks that every source revision names an existing source, and every
/// recorded assertion is a non-empty name.
fn check_evidence_index(evidence: &EvidenceIndex) -> Result<(), RegistryError> {
    for revision in evidence.revisions.values() {
        if !evidence.sources.contains_key(&revision.source) {
            return Err(RegistryError::MissingSource {
                revision: revision.id.clone(),
                source_id: revision.source.to_string(),
            });
        }
    }
    for observation in evidence.observations.values() {
        for assertion in &observation.assertions {
            if assertion.id.trim().is_empty() {
                return Err(RegistryError::EmptyAssertion {
                    observation: observation.id.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Checks the evidence of every established or disputed alternative.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist.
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
/// not exist.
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
            if record
                .assertions
                .iter()
                .any(|recorded| &recorded.id == assertion)
            {
                Ok(())
            } else {
                Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("assertion {assertion} of observation {observation}"),
                })
            }
        }
    }
}

/// Checks every evidence reference of a claim's evidence.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist.
pub fn check_evidence(
    evidence: &crate::evidence::EvidenceRefs,
    index: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    evidence
        .iter()
        .try_for_each(|reference| check_evidence_ref(reference, index, context))
}
fn check_provider_references(
    providers: &ProviderIndex,
    surfaces: &SurfaceIndex,
    evidence: &EvidenceIndex,
) -> Result<(), RegistryError> {
    for (id, surface) in surfaces {
        if !providers.contains_key(&surface.provider) {
            return Err(RegistryError::MissingReference {
                from: format!("surface {id}"),
                to: format!("provider {}", surface.provider),
            });
        }
    }
    for (provider_id, provider) in providers {
        for source in &provider.documentation.sources {
            if !evidence
                .revisions
                .values()
                .any(|revision| &revision.source == source)
            {
                return Err(RegistryError::MissingReference {
                    from: format!("provider {provider_id} documentation"),
                    to: format!("source {source}"),
                });
            }
        }
    }
    Ok(())
}

/// Checks every established or disputed model reference of a knowledge value.
///
/// # Errors
///
/// Returns [`RegistryError::MissingReference`] when a referenced model is not in
/// the dataset.
pub fn check_model_knowledge(
    knowledge: &Knowledge<ModelKey>,
    models: &ModelIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match knowledge {
        Knowledge::Unknown => Ok(()),
        Knowledge::Established(claim) => check_model(claim.value(), models, context),
        Knowledge::Disputed(dispute) => {
            for alternative in dispute.alternatives() {
                check_model(alternative.value(), models, context)?;
            }
            Ok(())
        }
    }
}

/// Checks one model key reference.
fn check_model(key: &ModelKey, models: &ModelIndex, context: &str) -> Result<(), RegistryError> {
    if models.contains_key(key) {
        Ok(())
    } else {
        Err(RegistryError::MissingReference {
            from: context.to_owned(),
            to: format!("model {key}"),
        })
    }
}
