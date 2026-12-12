//! Guarded merging of researched `SubQ` records into a candidate proposal.

use icr::{
    canonical::canonical_digest,
    evidence::EvidenceRefs,
    integration::{
        EntityRef, ExpectedState, Mutation, PropertyPointer, PropertyRef, ProposalPayload,
        ProposedChange, is_knowledge_document,
    },
};
use serde_json::Value;

mod knowledge;

pub(super) fn add_or_merge_record<T: serde::Serialize>(
    base: &Value,
    changes: &mut Vec<ProposedChange>,
    entity: EntityRef,
    value: &T,
) -> Result<(), String> {
    let incoming = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let existing = entity
        .segments()
        .iter()
        .try_fold(base, |document, segment| document.as_object()?.get(segment));
    if let Some(existing) = existing {
        return merge_value(existing, &incoming, &entity, &mut Vec::new(), changes);
    }
    changes.push(ProposedChange {
        target: target(entity, &[]),
        expected: ExpectedState::Absent,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(incoming).map_err(|error| error.to_string())?,
        },
    });
    Ok(())
}

fn merge_value(
    existing: &Value,
    incoming: &Value,
    entity: &EntityRef,
    path: &mut Vec<String>,
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if existing == incoming || is_retrieval_time(entity, path) {
        return Ok(());
    }
    if is_knowledge_document(incoming) {
        if !is_knowledge_document(existing) {
            return conflict(entity, path);
        }
        return merge_knowledge(existing, incoming, entity, path, changes);
    }
    match (existing, incoming) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, new_value) in new {
                path.push(key.clone());
                let result = if let Some(old_value) = old.get(key) {
                    merge_value(old_value, new_value, entity, path, changes)
                } else {
                    set_new_value(new_value, entity, path, changes)
                };
                path.pop();
                result?;
            }
            Ok(())
        }
        (Value::Array(old), Value::Array(new)) => merge_array(old, new, entity, path, changes),
        _ => push_structural_set(existing, incoming, entity, path, changes),
    }
}

fn merge_array(
    existing: &[Value],
    incoming: &[Value],
    entity: &EntityRef,
    path: &[String],
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if existing.len() == incoming.len() {
        for (index, (old, new)) in existing.iter().zip(incoming).enumerate() {
            let mut item_path = path.to_vec();
            item_path.push(index.to_string());
            merge_value(old, new, entity, &mut item_path, changes)?;
        }
        return Ok(());
    }
    if !existing.iter().any(contains_knowledge) && !incoming.iter().any(contains_knowledge) {
        return push_structural_set(
            &Value::Array(existing.to_vec()),
            &Value::Array(incoming.to_vec()),
            entity,
            path,
            changes,
        );
    }
    if existing.len() > incoming.len()
        || !existing.iter().all(is_knowledge_document)
        || !incoming.iter().all(is_knowledge_document)
    {
        return conflict(entity, path);
    }
    let mut proposed = existing.to_vec();
    let mut semantic = Vec::new();
    for (index, (old, new)) in existing.iter().zip(incoming).enumerate() {
        let mut item_path = path.to_vec();
        item_path.push(index.to_string());
        merge_knowledge(old, new, entity, &item_path, &mut semantic)?;
    }
    for (index, item) in incoming.iter().enumerate().skip(existing.len()) {
        let mut placeholder = item.clone();
        let mut item_path = path.to_vec();
        item_path.push(index.to_string());
        extract_new_knowledge(
            &mut placeholder,
            entity,
            &item_path,
            &mut Vec::new(),
            &mut semantic,
        )?;
        proposed.push(placeholder);
    }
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
    changes.extend(semantic);
    Ok(())
}

fn set_new_value(
    incoming: &Value,
    entity: &EntityRef,
    path: &[String],
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    let mut structural = incoming.clone();
    let mut semantic = Vec::new();
    extract_new_knowledge(
        &mut structural,
        entity,
        path,
        &mut Vec::new(),
        &mut semantic,
    )?;
    changes.push(ProposedChange {
        target: target(entity.clone(), path),
        expected: ExpectedState::Absent,
        mutation: Mutation::Set {
            payload: ProposalPayload::new(structural).map_err(|error| error.to_string())?,
        },
    });
    changes.extend(semantic);
    Ok(())
}

fn extract_new_knowledge(
    value: &mut Value,
    entity: &EntityRef,
    parent: &[String],
    relative: &mut Vec<String>,
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if is_knowledge_document(value) {
        if value.get("state").and_then(Value::as_str) != Some("established") {
            return Ok(());
        }
        let claim = value
            .get("value")
            .cloned()
            .ok_or_else(|| "established knowledge has no value".to_owned())?;
        let evidence: EvidenceRefs = serde_json::from_value(
            value
                .get("evidence")
                .cloned()
                .ok_or_else(|| "established knowledge has no evidence".to_owned())?,
        )
        .map_err(|error| format!("invalid knowledge evidence: {error}"))?;
        *value = serde_json::json!({"state":"unknown"});
        let target_path = parent
            .iter()
            .chain(relative.iter())
            .cloned()
            .collect::<Vec<_>>();
        changes.push(ProposedChange {
            target: target(entity.clone(), &target_path),
            expected: ExpectedState::Present {
                digest: canonical_digest(value).map_err(|error| error.to_string())?,
            },
            mutation: Mutation::Establish {
                payload: ProposalPayload::new(claim).map_err(|error| error.to_string())?,
                evidence,
            },
        });
        return Ok(());
    }
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                relative.push(key.clone());
                let result = extract_new_knowledge(child, entity, parent, relative, changes);
                relative.pop();
                result?;
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter_mut().enumerate() {
                relative.push(index.to_string());
                let result = extract_new_knowledge(child, entity, parent, relative, changes);
                relative.pop();
                result?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

use knowledge::merge_knowledge;

fn push_structural_set(
    existing: &Value,
    incoming: &Value,
    entity: &EntityRef,
    path: &[String],
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if contains_knowledge(existing) || contains_knowledge(incoming) {
        return conflict(entity, path);
    }
    changes.push(ProposedChange {
        target: target(entity.clone(), path),
        expected: ExpectedState::Present {
            digest: canonical_digest(existing).map_err(|error| error.to_string())?,
        },
        mutation: Mutation::Set {
            payload: ProposalPayload::new(incoming.clone()).map_err(|error| error.to_string())?,
        },
    });
    Ok(())
}

fn contains_knowledge(value: &Value) -> bool {
    if is_knowledge_document(value) {
        return true;
    }
    match value {
        Value::Object(fields) => fields.values().any(contains_knowledge),
        Value::Array(items) => items.iter().any(contains_knowledge),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

fn is_retrieval_time(entity: &EntityRef, path: &[String]) -> bool {
    matches!((entity, path), (EntityRef::SourceRevision(_), [field]) if field == "retrieved_at")
        || matches!((entity, path), (EntityRef::Observation(_), [field]) if field == "observed_at")
}

fn target(entity: EntityRef, path: &[String]) -> PropertyRef {
    let segments: Vec<_> = path.iter().map(String::as_str).collect();
    PropertyRef::new(entity, PropertyPointer::from_segments(&segments))
}

fn conflict<T>(entity: &EntityRef, path: &[String]) -> Result<T, String> {
    Err(format!(
        "existing {}{} conflicts with live research",
        entity.address(),
        path.join("/")
    ))
}
