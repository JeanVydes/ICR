//! Conservative merging for structural and knowledge-bearing arrays.

use super::{
    conflict, contains_knowledge, extract_new_knowledge, is_knowledge_document, merge_knowledge,
    merge_value, push_structural_set, target,
};
use icr::canonical::canonical_digest;
use icr::integration::{EntityRef, ExpectedState, Mutation, ProposalPayload, ProposedChange};
use serde_json::Value;

#[cfg(test)]
#[path = "array_tests.rs"]
mod tests;

pub(super) fn merge_array(
    existing: &[Value],
    incoming: &[Value],
    entity: &EntityRef,
    path: &[String],
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if !existing.iter().any(contains_knowledge) && !incoming.iter().any(contains_knowledge) {
        let mut merged = existing.to_vec();
        for item in incoming {
            if !merged.contains(item) {
                merged.push(item.clone());
            }
        }
        if merged != existing {
            push_structural_set(
                &Value::Array(existing.to_vec()),
                &Value::Array(merged),
                entity,
                path,
                changes,
            )?;
        }
        return Ok(());
    }
    let direct_knowledge =
        existing.iter().all(is_knowledge_document) && incoming.iter().all(is_knowledge_document);
    if !direct_knowledge
        && (!existing.iter().all(contains_knowledge) || !incoming.iter().all(contains_knowledge))
    {
        return conflict(entity, path);
    }
    let mut semantic = Vec::new();
    let mut proposed = existing.to_vec();
    if direct_knowledge {
        merge_direct_knowledge(
            existing,
            incoming,
            entity,
            path,
            &mut proposed,
            &mut semantic,
        )?;
    } else {
        merge_composite_knowledge(incoming, entity, path, &mut proposed, &mut semantic)?;
    }
    if proposed != existing {
        changes.push(ProposedChange {
            target: target(entity.clone(), path),
            expected: ExpectedState::Present {
                digest: canonical_digest(&Value::Array(existing.to_vec()))
                    .map_err(|error| error.to_string())?,
            },
            mutation: Mutation::Set {
                payload: ProposalPayload::new(Value::Array(proposed))
                    .map_err(|error| error.to_string())?,
            },
        });
    }
    changes.extend(semantic);
    Ok(())
}

fn merge_direct_knowledge(
    existing: &[Value],
    incoming: &[Value],
    entity: &EntityRef,
    path: &[String],
    proposed: &mut Vec<Value>,
    semantic: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    for item in incoming {
        let Some(value) = knowledge_value(item) else {
            continue;
        };
        if let Some(index) = existing
            .iter()
            .position(|previous| knowledge_has_value(previous, value))
        {
            let Some(previous) = existing.get(index) else {
                return conflict(entity, path);
            };
            let mut item_path = path.to_vec();
            item_path.push(index.to_string());
            merge_knowledge(previous, item, entity, &item_path, semantic)?;
            continue;
        }
        append_with_semantics(item, entity, path, proposed, semantic)?;
    }
    Ok(())
}

fn merge_composite_knowledge(
    incoming: &[Value],
    entity: &EntityRef,
    path: &[String],
    proposed: &mut Vec<Value>,
    semantic: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    for item in incoming {
        let identity = composite_identity(item, path);
        let matches: Vec<_> = proposed
            .iter()
            .enumerate()
            .filter_map(|(index, previous)| {
                (composite_identity(previous, path) == identity).then_some(index)
            })
            .collect();
        match matches.as_slice() {
            [index] => {
                let previous = proposed.get(*index).ok_or_else(|| {
                    format!("{} has an invalid composite array index", entity.address())
                })?;
                let mut item_path = path.to_vec();
                item_path.push(index.to_string());
                merge_value(previous, item, entity, &mut item_path, semantic)?;
            }
            [] => append_with_semantics(item, entity, path, proposed, semantic)?,
            _ => return conflict(entity, path),
        }
    }
    Ok(())
}

fn composite_identity(value: &Value, path: &[String]) -> Value {
    if path.last().is_some_and(|segment| segment == "operations") {
        if let Some(operation) = value.get("operation") {
            return serde_json::json!({"operation":operation});
        }
    }
    structural_identity(value)
}

fn append_with_semantics(
    item: &Value,
    entity: &EntityRef,
    path: &[String],
    proposed: &mut Vec<Value>,
    semantic: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    let index = proposed.len();
    let mut placeholder = item.clone();
    let mut item_path = path.to_vec();
    item_path.push(index.to_string());
    extract_new_knowledge(
        &mut placeholder,
        entity,
        &item_path,
        &mut Vec::new(),
        semantic,
    )?;
    proposed.push(placeholder);
    Ok(())
}

/// Clones a composite record and erases nested knowledge values to derive its
/// stable structural identity independently of evidence and claim changes.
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

fn knowledge_value(knowledge: &Value) -> Option<&Value> {
    if knowledge.get("state").and_then(Value::as_str) == Some("established") {
        knowledge.get("value")
    } else {
        None
    }
}

fn knowledge_has_value(knowledge: &Value, value: &Value) -> bool {
    match knowledge.get("state").and_then(Value::as_str) {
        Some("established") => knowledge.get("value") == Some(value),
        Some("disputed") => knowledge
            .get("alternatives")
            .and_then(Value::as_array)
            .is_some_and(|alternatives| {
                alternatives
                    .iter()
                    .any(|alternative| alternative.get("value") == Some(value))
            }),
        _ => false,
    }
}
