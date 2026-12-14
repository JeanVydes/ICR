//! Cross-entity validation of a parsed dataset.

use std::collections::BTreeSet;

use crate::{
    evidence::EvidenceIndex,
    identity::{OfferingId, SurfaceId},
    records::Offering,
    registry::{
        ContractIndex, ModelIndex, OfferingIndex, ProviderIndex, Registry, RegistryError,
        SurfaceIndex, check_knowledge_evidence, check_model_knowledge,
    },
};

use super::validate_contract::{validate_contract, validate_contract_evidence_scopes};
use super::validate_evidence::{
    EvidenceScope, check_evidence_index, check_knowledge_evidence_scope, check_observation_targets,
};

/// Validates parsed records as one coherent graph.
///
/// # Errors
///
/// Returns the first [`RegistryError`] found: an identity mismatch, a dangling
/// or inconsistent reference, a duplicate binding, an unbound offering, or an
/// evidence reference that does not exist.
pub fn validate_registry(
    providers: ProviderIndex,
    models: ModelIndex,
    offerings: OfferingIndex,
    surfaces: SurfaceIndex,
    contracts: ContractIndex,
    evidence: EvidenceIndex,
) -> Result<Registry, RegistryError> {
    check_keys(&providers, &models, &surfaces, &contracts, &evidence)?;
    for (id, offering) in &offerings {
        validate_offering(
            id, offering, &providers, &models, &surfaces, &contracts, &evidence,
        )?;
    }
    for (id, contract) in &contracts {
        validate_contract(id, contract, &surfaces, &evidence)?;
        super::validate_facts::check_sources(contract, &models)?;
    }
    check_provider_references(&providers, &surfaces, &evidence)?;
    check_evidence_index(&evidence)?;
    check_observation_targets(&evidence, &providers, &surfaces)?;
    for (id, offering) in &offerings {
        let scopes: Vec<_> = offering
            .bindings
            .iter()
            .map(|binding| EvidenceScope::for_binding(&offering.provider, binding))
            .collect();
        check_knowledge_evidence_scope(
            &offering.model,
            &evidence,
            &format!("offering {id} model"),
            &scopes,
        )?;
        check_knowledge_evidence_scope(
            &offering.lifecycle,
            &evidence,
            &format!("offering {id} lifecycle"),
            &scopes,
        )?;
    }
    for (id, contract) in &contracts {
        validate_contract_evidence_scopes(id, contract, &offerings, &surfaces, &evidence)?;
    }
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
        let scope = [EvidenceScope::for_surface(&surface.provider, id)];
        check_knowledge_evidence_scope(
            &surface.base_url,
            &evidence,
            &format!("surface {id} base url"),
            &scope,
        )?;
        for (endpoint, route) in &surface.routes {
            check_knowledge_evidence(
                route,
                &evidence,
                &format!("surface {id} route {}", endpoint.as_str()),
            )?;
            check_knowledge_evidence_scope(
                route,
                &evidence,
                &format!("surface {id} route {}", endpoint.as_str()),
                &scope,
            )?;
        }
    }
    Ok(Registry::from_validated(
        providers, models, offerings, surfaces, contracts, evidence,
    ))
}

/// Checks that every record's identity field agrees with its location.
fn check_keys(
    providers: &ProviderIndex,
    models: &ModelIndex,
    surfaces: &SurfaceIndex,
    contracts: &ContractIndex,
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
    for (id, contract) in contracts {
        if id != &contract.id {
            return Err(RegistryError::KeyMismatch {
                path: format!("contracts/{id}"),
                declared: contract.id.to_string(),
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
    for (id, source) in &evidence.sources {
        if id != &source.id {
            return Err(RegistryError::EvidenceKeyMismatch {
                path: format!("evidence sources/{id}"),
                declared: source.id.to_string(),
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
    contracts: &ContractIndex,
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
    // Referential checks follow the structural ones, so a malformed binding is
    // reported as malformed before its target is looked up.
    for binding in &offering.bindings {
        let Some(contract) = contracts.get(&binding.contract) else {
            return Err(RegistryError::MissingReference {
                from: format!("offering {id} binding"),
                to: format!("contract {}", binding.contract),
            });
        };
        // A binding selects a surface; the contract it names must describe
        // that same surface, or the effective contract would combine routes,
        // wire semantics and quirks of unrelated surfaces.
        if contract.surface != binding.surface {
            return Err(RegistryError::ContractSurfaceMismatch {
                offering: id.clone(),
                binding_surface: binding.surface.clone(),
                contract: binding.contract.clone(),
                contract_surface: contract.surface.clone(),
            });
        }
    }
    Ok(())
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
