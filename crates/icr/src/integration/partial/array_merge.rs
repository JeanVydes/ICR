//! Conservative merging for structural and knowledge-bearing arrays.

use super::{
    conflict, contains_knowledge, is_knowledge_document, merge_knowledge, merge_value,
    push_structural_set, target,
};
use crate::{
    canonical::canonical_digest,
    integration::{EntityRef, ExpectedState, Mutation, ProposalPayload, ProposedChange},
};
use serde_json::Value;

use super::array_identity::{composite_identity, has_domain_identity, is_quirk_assertion_array};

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
        if has_domain_identity(entity, path) {
            let mut proposed = existing.to_vec();
            let mut semantic = Vec::new();
            merge_composite_knowledge(incoming, entity, path, &mut proposed, &mut semantic)?;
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
            return Ok(());
        }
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
        let Some(value) = knowledge_value(item, entity, path)? else {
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
        append_item(item, proposed);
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
        if contains_disputed_knowledge(item) {
            return Err(format!(
                "cannot merge disputed knowledge inside {}{}; submit an explicit proposal for each affected claim",
                entity.address(),
                path.join("/")
            ));
        }
        let identity = composite_identity(item, entity, path)?;
        let mut matches = Vec::new();
        for (index, previous) in proposed.iter().enumerate() {
            if composite_identity(previous, entity, path)? == identity {
                matches.push(index);
            }
        }
        match matches.as_slice() {
            [first, rest @ ..] => {
                if !rest.is_empty() && !is_quirk_assertion_array(entity, path) {
                    return conflict(entity, path);
                }
                for index in std::iter::once(first).chain(rest) {
                    let previous = proposed.get(*index).ok_or_else(|| {
                        format!("{} has an invalid composite array index", entity.address())
                    })?;
                    let mut item_path = path.to_vec();
                    item_path.push(index.to_string());
                    merge_value(previous, item, entity, &mut item_path, semantic)?;
                }
            }
            [] => append_item(item, proposed),
        }
    }
    Ok(())
}

fn append_item(item: &Value, proposed: &mut Vec<Value>) {
    // An array addition is one guarded ancestor replacement. Including nested
    // semantic mutations would overlap this target and fail proposal shape
    // validation; the ancestor authority ensures every existing knowledge
    // document remains byte-for-byte equivalent before accepting the append.
    proposed.push(item.clone());
}

fn knowledge_value<'a>(
    knowledge: &'a Value,
    entity: &EntityRef,
    path: &[String],
) -> Result<Option<&'a Value>, String> {
    match knowledge.get("state").and_then(Value::as_str) {
        Some("unknown") => Ok(None),
        Some("established") => knowledge
            .get("value")
            .map(Some)
            .ok_or_else(|| "established knowledge has no value".to_owned()),
        Some("disputed") => Err(format!(
            "cannot merge a disputed entry into the knowledge array at {}{}; submit an explicit proposal for each affected claim",
            entity.address(),
            path.join("/")
        )),
        _ => Err(format!(
            "invalid knowledge entry in array at {}{}",
            entity.address(),
            path.join("/")
        )),
    }
}

fn contains_disputed_knowledge(value: &Value) -> bool {
    if is_knowledge_document(value)
        && value.get("state").and_then(Value::as_str) == Some("disputed")
    {
        return true;
    }
    match value {
        Value::Object(fields) => fields.values().any(contains_disputed_knowledge),
        Value::Array(items) => items.iter().any(contains_disputed_knowledge),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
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
