//! Semantic identities for mergeable Registry collections.

use crate::{integration::EntityRef, records::QuirkAssertion};
use serde_json::Value;

use super::is_knowledge_document;

pub(super) fn composite_identity(
    value: &Value,
    entity: &EntityRef,
    path: &[String],
) -> Result<Value, String> {
    use crate::identity::SurfaceId;
    let path: Vec<_> = path.iter().map(String::as_str).collect();
    match (entity, path.as_slice()) {
        (EntityRef::Contract(_), ["wire", "operations"]) => {
            let operation: norte::InferenceOperation = serde_json::from_value(
                value
                    .get("operation")
                    .cloned()
                    .ok_or_else(|| "wire operation entry has no operation identity".to_owned())?,
            )
            .map_err(|_| "wire operation entry has an invalid operation identity".to_owned())?;
            Ok(serde_json::json!({"operation":operation}))
        }
        (EntityRef::Offering(_), ["bindings"]) => {
            let surface: SurfaceId = serde_json::from_value(
                value
                    .get("surface")
                    .cloned()
                    .ok_or_else(|| "offering binding has no surface identity".to_owned())?,
            )
            .map_err(|_| "offering binding has an invalid surface identity".to_owned())?;
            Ok(serde_json::json!({"surface":surface}))
        }
        (EntityRef::Contract(_), ["quirks", "assertions"]) => {
            let assertion: QuirkAssertion = serde_json::from_value(value.clone())
                .map_err(|_| "quirk assertion has an invalid domain identity".to_owned())?;
            let category = crate::records::semantic_quirk_category(assertion.deviation.value());
            Ok(serde_json::json!({
                "surface":assertion.surface,
                "operation":assertion.operation,
                "scope":assertion.scope,
                "category":category,
            }))
        }
        _ => Ok(structural_identity(value)),
    }
}

pub(super) fn has_domain_identity(entity: &EntityRef, path: &[String]) -> bool {
    let path: Vec<_> = path.iter().map(String::as_str).collect();
    matches!(
        (entity, path.as_slice()),
        (
            EntityRef::Contract(_),
            ["wire", "operations"] | ["quirks", "assertions"]
        ) | (EntityRef::Offering(_), ["bindings"])
    )
}

pub(super) fn is_quirk_assertion_array(entity: &EntityRef, path: &[String]) -> bool {
    matches!(
        (
            entity,
            path.iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
        ),
        (EntityRef::Contract(_), ["quirks", "assertions"])
    )
}

/// Erases nested knowledge to derive a composite record's structural identity.
fn structural_identity(value: &Value) -> Value {
    let mut identity = value.clone();
    normalize_knowledge(&mut identity);
    identity
}

fn normalize_knowledge(value: &mut Value) {
    if is_knowledge_document(value) {
        *value = serde_json::json!({"state":"unknown"});
        return;
    }
    match value {
        Value::Object(fields) => fields.values_mut().for_each(normalize_knowledge),
        Value::Array(items) => {
            if items.iter().all(is_knowledge_document) {
                *value = serde_json::json!({"icr_knowledge_array":true});
            } else {
                items.iter_mut().for_each(normalize_knowledge);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
