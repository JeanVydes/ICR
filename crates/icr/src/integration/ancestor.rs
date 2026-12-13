//! Mutations of an ancestor that contains knowledge documents.
//!
//! Replacing a parent record must not change the knowledge inside it: that
//! would bypass the semantic operations. The replacement is compared with the
//! original at every knowledge path below the ancestor, and rejected on any
//! difference. Everything else in the ancestor may change.
//!
//! Removing an ancestor removes the knowledge inside it, which no generic
//! operation may do: a removal is only authorized when the ancestor holds no
//! knowledge at all. Otherwise the knowledge must be withdrawn, superseded or
//! corrected through its semantic operation first, or the containing entity
//! retired through an explicit entity-level operation.

use serde_json::Value;

use crate::integration::{IntegrationError, Mutation, document};

/// Applies `mutation` to `segments`, an ancestor of `knowledge_below`.
///
/// `knowledge_below` is relative to the ancestor value, not to the record:
/// [`get_at`](document::get_at) is applied to the value at `segments`.
///
/// # Errors
///
/// Returns [`IntegrationError::UnauthorizedMutation`] when a mutation would
/// change or remove knowledge, and [`IntegrationError::Rejected`] when the
/// write fails.
pub fn apply_ancestor(
    candidate: &mut Value,
    segments: &[String],
    current: Option<&Value>,
    knowledge_below: &[Vec<String>],
    mutation: &Mutation,
) -> Result<(), IntegrationError> {
    let original = current.cloned().unwrap_or(Value::Null);
    match mutation {
        Mutation::Set { payload } => {
            // The ancestor itself is the record at `segments`: the payload
            // replaces it. Knowledge below it must survive unchanged.
            let proposed = payload.as_value().clone();
            for path in knowledge_below {
                if !preserves(&original, &proposed, path) {
                    return Err(IntegrationError::UnauthorizedMutation {
                        target: format!("{}/{}", segments.join("/"), path.join("/")),
                        mutation: "replacing an ancestor would change knowledge".to_owned(),
                    });
                }
            }
            if segments.is_empty() {
                *candidate = proposed;
                Ok(())
            } else {
                document::set_at(candidate, segments, proposed).map_err(|error| {
                    IntegrationError::Rejected {
                        target: segments.join("/"),
                        reason: error.to_string(),
                    }
                })
            }
        }
        Mutation::Remove if knowledge_below.is_empty() => document::remove_at(candidate, segments)
            .map(|_| ())
            .map_err(|error| IntegrationError::Rejected {
                target: segments.join("/"),
                reason: error.to_string(),
            }),
        Mutation::Remove => Err(IntegrationError::UnauthorizedMutation {
            target: segments.join("/"),
            mutation: "removing an ancestor would remove knowledge".to_owned(),
        }),
        other => Err(IntegrationError::UnauthorizedMutation {
            target: segments.join("/"),
            mutation: format!("{other:?}"),
        }),
    }
}

/// Whether the knowledge at `path` is unchanged between the two documents.
///
/// A path that is absent on both sides is unchanged. A comparison between two
/// absent paths is only meaningful when the path was actually reached, so the
/// check first requires that the original document holds the knowledge: a
/// path collected from the document cannot be missing from it, and a missing
/// one is a coordination error rather than proof of preservation.
fn preserves(original: &Value, proposed: &Value, path: &[String]) -> bool {
    match document::get_at(original, path) {
        Some(before) => document::get_at(proposed, path) == Some(before),
        None => false,
    }
}
