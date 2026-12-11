//! Comparing the Registry's keyed entity collections.
//!
//! Provider and model maps are compared by identity key, never by position, so
//! inserting one record cannot renumber every later change.

use std::collections::BTreeMap;

use crate::{
    canonical::CanonicalError,
    integration::EntityRef,
    knowledge::Knowledge,
    records::{ApiSurface, ModelRecord, Offering, OfferingBinding, Provider},
};

use super::{
    ChangeAddress, SemanticChange,
    evidence::compare_field,
    knowledge::{Style, compare as compare_knowledge},
    sink::{ChangeSink, render},
};

/// Compares the providers by identity.
pub(super) fn compare_providers(
    before: &BTreeMap<norte_core::ProviderId, Provider>,
    after: &BTreeMap<norte_core::ProviderId, Provider>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, provider) in after {
        let address = ChangeAddress::entity(EntityRef::Provider(id.clone()));
        match before.get(id) {
            Some(previous) => {
                compare_field(&address, "name", &previous.name, &provider.name, sink)?;
                super::compare_optional(
                    &address,
                    "website",
                    previous.website.as_ref(),
                    provider.website.as_ref(),
                    sink,
                )?;
                compare_source_list(
                    &address.with_segments(&["documentation", "sources"]),
                    &previous.documentation.sources,
                    &provider.documentation.sources,
                    sink,
                )?;
                compare_knowledge(
                    &address.with_segments(&["lifecycle"]),
                    &previous.lifecycle,
                    &provider.lifecycle,
                    Style::Lifecycle,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Provider(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares the model records by identity.
pub(super) fn compare_models(
    before: &BTreeMap<crate::identity::ModelKey, ModelRecord>,
    after: &BTreeMap<crate::identity::ModelKey, ModelRecord>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (key, model) in after {
        let address = ChangeAddress::entity(EntityRef::Model(key.clone()));
        match before.get(key) {
            Some(previous) => {
                compare_field(&address, "name", &previous.name, &model.name, sink)?;
                compare_knowledge(
                    &address.with_segments(&["lifecycle"]),
                    &previous.lifecycle,
                    &model.lifecycle,
                    Style::Lifecycle,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for key in before.keys() {
        if !after.contains_key(key) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Model(key.clone())),
            });
        }
    }
    Ok(())
}

/// Compares the offerings by identity, and their bindings by surface.
pub(super) fn compare_offerings(
    before: &BTreeMap<crate::identity::OfferingId, Offering>,
    after: &BTreeMap<crate::identity::OfferingId, Offering>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, offering) in after {
        let address = ChangeAddress::entity(EntityRef::Offering(id.clone()));
        match before.get(id) {
            Some(previous) => {
                compare_field(
                    &address,
                    "provider",
                    &previous.provider,
                    &offering.provider,
                    sink,
                )?;
                compare_knowledge(
                    &address.with_segments(&["model"]),
                    &previous.model,
                    &offering.model,
                    Style::Knowledge,
                    sink,
                )?;
                compare_bindings(&address, &previous.bindings, &offering.bindings, sink)?;
                compare_knowledge(
                    &address.with_segments(&["lifecycle"]),
                    &previous.lifecycle,
                    &offering.lifecycle,
                    Style::Lifecycle,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Offering(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares bindings keyed by surface, never by list position.
fn compare_bindings(
    address: &ChangeAddress,
    before: &[OfferingBinding],
    after: &[OfferingBinding],
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let before = index_bindings(before);
    let after_index = index_bindings(after);
    for (surface, binding) in &after_index {
        let target = address.with_segments(&["bindings", surface]);
        match before.get(surface) {
            Some(previous) => {
                compare_field(
                    &target,
                    "model_id",
                    &previous.model_id,
                    &binding.model_id,
                    sink,
                )?;
                compare_field(
                    &target,
                    "contract",
                    &previous.contract,
                    &binding.contract,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::ValueChanged {
                target,
                before: None,
                after: Some(render(binding)?),
            }),
        }
    }
    for (surface, binding) in &before {
        if !after_index.contains_key(surface) {
            sink.push(SemanticChange::ValueChanged {
                target: address.with_segments(&["bindings", surface]),
                before: Some(render(binding)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// Offering bindings keyed by surface.
fn index_bindings(bindings: &[OfferingBinding]) -> BTreeMap<String, &OfferingBinding> {
    bindings
        .iter()
        .map(|binding| (binding.surface.to_string(), binding))
        .collect()
}

/// Compares the API surfaces by identity.
pub(super) fn compare_surfaces(
    before: &BTreeMap<crate::identity::SurfaceId, ApiSurface>,
    after: &BTreeMap<crate::identity::SurfaceId, ApiSurface>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, surface) in after {
        let address = ChangeAddress::entity(EntityRef::Surface(id.clone()));
        match before.get(id) {
            Some(previous) => {
                compare_field(
                    &address,
                    "provider",
                    &previous.provider,
                    &surface.provider,
                    sink,
                )?;
                compare_field(&address, "wire", &previous.wire, &surface.wire, sink)?;
                compare_knowledge(
                    &address.with_segments(&["base_url"]),
                    &previous.base_url,
                    &surface.base_url,
                    Style::Knowledge,
                    sink,
                )?;
                compare_routes(&address, &previous.routes, &surface.routes, sink)?;
            }
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Surface(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares a surface's route knowledge keyed by endpoint.
fn compare_routes(
    address: &ChangeAddress,
    before: &BTreeMap<norte_types::Endpoint, Knowledge<String>>,
    after: &BTreeMap<norte_types::Endpoint, Knowledge<String>>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (endpoint, route) in after {
        let target = address.with_segments(&["routes", endpoint.as_str()]);
        match before.get(endpoint) {
            Some(previous) => compare_knowledge(&target, previous, route, Style::Knowledge, sink)?,
            None => sink.push(SemanticChange::ValueChanged {
                target,
                before: None,
                after: Some(render(route)?),
            }),
        }
    }
    for (endpoint, route) in before {
        if !after.contains_key(endpoint) {
            sink.push(SemanticChange::ValueChanged {
                target: address.with_segments(&["routes", endpoint.as_str()]),
                before: Some(render(route)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// Compares a documentation source list as a set.
fn compare_source_list(
    address: &ChangeAddress,
    before: &[crate::identity::SourceId],
    after: &[crate::identity::SourceId],
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let first: std::collections::BTreeSet<&crate::identity::SourceId> = before.iter().collect();
    let second: std::collections::BTreeSet<&crate::identity::SourceId> = after.iter().collect();
    for source in second.difference(&first) {
        sink.push(SemanticChange::ValueChanged {
            target: address.with_segments(&[source.as_str()]),
            before: None,
            after: Some(render(source)?),
        });
    }
    for source in first.difference(&second) {
        sink.push(SemanticChange::ValueChanged {
            target: address.with_segments(&[source.as_str()]),
            before: Some(render(source)?),
            after: None,
        });
    }
    Ok(())
}
