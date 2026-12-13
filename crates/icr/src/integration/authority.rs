//! Classifying a JSON Pointer address as a semantic target.
//!
//! A pointer is only an address. Before any mutation is applied, the address is
//! resolved against the record and classified:
//!
//! - [`SemanticTarget::Knowledge`]: exactly one knowledge document. Only the
//!   semantic operations (establish, dispute, attach evidence, resolve,
//!   supersede, correct, withdraw) may change it.
//! - [`SemanticTarget::KnowledgeInternal`]: a path inside a knowledge document,
//!   such as `/lifecycle/value` or `/lifecycle/evidence/0`. Generic writes are
//!   always rejected: they would bypass the semantic operations.
//! - [`SemanticTarget::Ancestor`]: a path that contains knowledge documents,
//!   such as a whole record. A replacement is checked against every knowledge
//!   document below it.
//! - [`SemanticTarget::Structural`]: a path with no knowledge inside it.
//!
//! The classification is structural, so it follows the actual record rather
//! than a hand-kept list of field names.

use serde_json::Value;

/// What a pointer addresses inside one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticTarget {
    /// Exactly one knowledge document.
    Knowledge {
        /// The path to it, relative to the record.
        path: Vec<String>,
    },
    /// A location inside a knowledge document.
    KnowledgeInternal {
        /// The path to the knowledge document.
        path: Vec<String>,
        /// The remaining segments inside it.
        remainder: Vec<String>,
    },
    /// A location containing knowledge documents below it.
    Ancestor {
        /// The path to the ancestor.
        path: Vec<String>,
        /// The paths of the knowledge documents below it, relative to the
        /// ancestor value rather than to the record.
        knowledge_below: Vec<Vec<String>>,
    },
    /// A location with no knowledge inside it.
    Structural {
        /// The path to it.
        path: Vec<String>,
    },
    /// A location that does not exist yet in the record.
    Absent {
        /// The path to it.
        path: Vec<String>,
    },
}

impl SemanticTarget {
    /// The address of the target relative to its record.
    #[must_use]
    pub fn address(&self) -> String {
        match self {
            Self::Knowledge { path }
            | Self::Ancestor { path, .. }
            | Self::Structural { path }
            | Self::Absent { path } => format!("/{}", path.join("/")),
            Self::KnowledgeInternal { path, remainder } => {
                format!("/{}/{}", path.join("/"), remainder.join("/"))
            }
        }
    }
}

/// Whether `value` is a knowledge document.
///
/// It is recognized by its tagged wire shape, which the knowledge module owns.
#[must_use]
pub fn is_knowledge_document(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    match object.get("state").and_then(Value::as_str) {
        Some("unknown") => true,
        Some("established") => object.contains_key("value") && object.contains_key("evidence"),
        Some("disputed") => object.contains_key("alternatives"),
        _ => false,
    }
}

/// Classifies `segments` relative to the record `document`.
#[must_use]
pub fn classify(document: &Value, segments: &[String]) -> SemanticTarget {
    let mut current = document;
    let mut path: Vec<String> = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        if is_knowledge_document(current) {
            return SemanticTarget::KnowledgeInternal {
                path,
                remainder: segments.get(index..).unwrap_or_default().to_vec(),
            };
        }
        let Some(next) = descend(current, segment) else {
            // The target does not exist yet, so it holds no knowledge to
            // protect. Creating it is not automatically structural authority:
            // the creation policy decides whether a write may introduce
            // knowledge there, and a knowledge-shaped payload is refused by
            // the caller rather than accepted as a plain property.
            return SemanticTarget::Absent {
                path: segments.to_vec(),
            };
        };
        current = next;
        path.push(segment.clone());
    }
    if is_knowledge_document(current) {
        return SemanticTarget::Knowledge { path };
    }
    // A `Claim<T>` is domain knowledge too, but it is not tagged by `state`:
    // it serializes as a value with its evidence. Recognizing it here keeps a
    // generic write from rewriting a claim and its support.
    if is_claim_document(current) {
        return SemanticTarget::Knowledge { path };
    }
    let mut knowledge_below = Vec::new();
    // Relative to `current`, the value at `segments`: the caller compares them
    // against that ancestor value, not against the whole record.
    collect_knowledge_paths(current, &[], &mut knowledge_below);
    if knowledge_below.is_empty() {
        SemanticTarget::Structural { path }
    } else {
        SemanticTarget::Ancestor {
            path,
            knowledge_below,
        }
    }
}

/// The value at one segment, if it exists.
fn descend<'a>(value: &'a Value, segment: &str) -> Option<&'a Value> {
    match value {
        Value::Object(fields) => fields.get(segment),
        Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

/// Whether `value` is a claim document: a value with its evidence.
///
/// A claim is knowledge the knowledge module owns, even though its wire form
/// has no `state` tag, so a structural write must not replace it.
#[must_use]
pub fn is_claim_document(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    object.len() == 2 && object.contains_key("value") && object.contains_key("evidence")
}

/// Every knowledge document path below `value`, prefixed by `prefix`.
pub(crate) fn collect_knowledge_paths(
    value: &Value,
    prefix: &[String],
    found: &mut Vec<Vec<String>>,
) {
    if is_knowledge_document(value) || is_claim_document(value) {
        found.push(prefix.to_vec());
        return;
    }
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                let mut path = prefix.to_vec();
                path.push(key.clone());
                collect_knowledge_paths(child, &path, found);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                let mut path = prefix.to_vec();
                path.push(index.to_string());
                collect_knowledge_paths(child, &path, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
