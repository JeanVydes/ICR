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
    check_keys(&providers, &models, &surfaces)?;
    for (id, offering) in &offerings {
        validate_offering(id, offering, &providers, &models, &surfaces)?;
    }
    check_provider_references(&providers, &surfaces, &evidence)?;
    Ok(Registry::from_validated(
        providers, models, offerings, surfaces, evidence,
    ))
}

/// Checks that every record's identity field agrees with its location.
fn check_keys(
    providers: &ProviderIndex,
    models: &ModelIndex,
    surfaces: &SurfaceIndex,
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

/// Checks that surfaces and documentation belong to existing providers and
/// sources.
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
