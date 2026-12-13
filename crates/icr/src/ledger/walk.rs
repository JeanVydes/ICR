//! Walking two Registry documents and recording their differences.
//!
//! The walk compares canonical JSON, so formatting and key order cannot appear
//! as changes, and it classifies each difference by its domain meaning rather
//! than by its text.

use crate::ledger::SemanticChange;

/// Compares two values at `path`, recording their differences.
pub(super) fn walk(
    before: &serde_json::Value,
    after: &serde_json::Value,
    path: &mut Vec<String>,
    changes: &mut Vec<SemanticChange>,
) {
    use serde_json::Value;
    match (before, after) {
        (Value::Object(left), Value::Object(right)) => {
            for (key, value) in left {
                path.push(key.clone());
                match right.get(key) {
                    Some(updated) if key == "evidence" => {
                        evidence_change(path, value, updated, changes);
                    }
                    Some(updated) => walk(value, updated, path, changes),
                    None => changes.push(removal(path, value)),
                }
                path.pop();
            }
            for (key, value) in right {
                if !left.contains_key(key) {
                    path.push(key.clone());
                    changes.push(addition(path, value));
                    path.pop();
                }
            }
        }
        (Value::Array(left), Value::Array(right)) => {
            for index in 0..left.len().max(right.len()) {
                path.push(index.to_string());
                match (left.get(index), right.get(index)) {
                    (Some(a), Some(b)) => walk(a, b, path, changes),
                    (Some(a), None) => changes.push(removal(path, a)),
                    (None, Some(b)) => changes.push(addition(path, b)),
                    (None, None) => {}
                }
                path.pop();
            }
        }
        (left, right) if left != right => changes.push(classification(path, left, right)),
        _ => {}
    }
}

/// Records an evidence array difference as added or removed references,
/// never as a cascade of indexed property changes.
fn evidence_change(
    path: &[String],
    before: &serde_json::Value,
    after: &serde_json::Value,
    changes: &mut Vec<SemanticChange>,
) {
    let entries = |value: &serde_json::Value| -> std::collections::BTreeSet<String> {
        value
            .as_array()
            .map(|items| items.iter().map(ToString::to_string).collect())
            .unwrap_or_default()
    };
    let before_entries = entries(before);
    let after_entries = entries(after);
    let added = after_entries.difference(&before_entries).count();
    let removed = before_entries.difference(&after_entries).count();
    let target = address_of(path);
    if added > 0 {
        changes.push(SemanticChange::EvidenceAdded {
            target: target.clone(),
            added,
        });
    }
    if removed > 0 {
        changes.push(SemanticChange::EvidenceRemoved { target, removed });
    }
}

/// A value that disappeared.
fn removal(path: &[String], value: &serde_json::Value) -> SemanticChange {
    let target = address_of(path);
    if is_record(path) {
        SemanticChange::EntityRemoved { target }
    } else {
        SemanticChange::PropertyRemoved {
            target,
            value: value.to_string(),
        }
    }
}

/// A value that appeared.
fn addition(path: &[String], value: &serde_json::Value) -> SemanticChange {
    let target = address_of(path);
    if is_record(path) {
        SemanticChange::EntityAdded { target }
    } else {
        SemanticChange::PropertyAdded {
            target,
            value: value.to_string(),
        }
    }
}

/// Whether `path` addresses a whole record, by the depth of its collection.
fn is_record(path: &[String]) -> bool {
    match path.first().map(String::as_str) {
        Some("evidence") => path.len() == 3,
        Some(_) => path.len() == 2,
        None => false,
    }
}

/// The address of `path`, as the dataset location it names.
fn address_of(path: &[String]) -> String {
    path.iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("/")
}

/// The category of a changed value.
fn classification(
    path: &[String],
    before: &serde_json::Value,
    after: &serde_json::Value,
) -> SemanticChange {
    let target = address_of(path);
    let last = path.last().map(String::as_str).unwrap_or_default();
    let state = |value: &serde_json::Value| {
        value
            .get("state")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned)
    };
    match (state(before), state(after)) {
        (Some(before_state), Some(after_state))
            if before_state == "unknown" && after_state == "established" =>
        {
            SemanticChange::UnknownToEstablished {
                target,
                value: after.to_string(),
            }
        }
        (Some(before_state), Some(after_state))
            if before_state == "established" && after_state == "disputed" =>
        {
            SemanticChange::EstablishedToDisputed { target }
        }
        (Some(before_state), Some(after_state))
            if before_state == "disputed" && after_state == "established" =>
        {
            SemanticChange::DisputeResolved {
                target,
                value: after.to_string(),
            }
        }
        _ if same_value_different_evidence(before, after) => {
            let (added, removed) = evidence_counts(before, after);
            if removed == 0 {
                SemanticChange::EvidenceAdded { target, added }
            } else {
                SemanticChange::EvidenceRemoved { target, removed }
            }
        }
        _ if last == "lifecycle" => SemanticChange::LifecycleChanged { target },
        _ if last == "applicability" || last == "scope" => {
            SemanticChange::ApplicabilityChanged { target }
        }
        _ if last == "validity" => SemanticChange::ValidityChanged { target },
        _ if last == "wire" || last == "operations" => {
            SemanticChange::WireSupportChanged { target }
        }
        _ => SemanticChange::ValueChanged {
            target,
            before: before.to_string(),
            after: after.to_string(),
        },
    }
}

/// Whether two knowledge documents hold the same value but different evidence.
fn same_value_different_evidence(before: &serde_json::Value, after: &serde_json::Value) -> bool {
    let strip = |value: &serde_json::Value| -> Option<serde_json::Value> {
        let mut value = value.clone();
        match value.get("state").and_then(serde_json::Value::as_str) {
            Some("established") => {
                let _ = value.as_object_mut()?.remove("evidence");
                Some(value)
            }
            Some("disputed") => {
                for alternative in value.get_mut("alternatives")?.as_array_mut()? {
                    let _ = alternative.as_object_mut()?.remove("evidence");
                }
                Some(value)
            }
            _ => None,
        }
    };
    match (strip(before), strip(after)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

/// How many evidence references were added and removed.
fn evidence_counts(before: &serde_json::Value, after: &serde_json::Value) -> (usize, usize) {
    let references = |value: &serde_json::Value| -> std::collections::BTreeSet<String> {
        let mut found = std::collections::BTreeSet::new();
        if let Some(entries) = value.get("evidence").and_then(serde_json::Value::as_array) {
            found.extend(entries.iter().map(ToString::to_string));
        }
        if let Some(alternatives) = value
            .get("alternatives")
            .and_then(serde_json::Value::as_array)
        {
            for alternative in alternatives {
                if let Some(entries) = alternative
                    .get("evidence")
                    .and_then(serde_json::Value::as_array)
                {
                    found.extend(entries.iter().map(ToString::to_string));
                }
            }
        }
        found
    };
    let before = references(before);
    let after = references(after);
    (
        after.difference(&before).count(),
        before.difference(&after).count(),
    )
}
