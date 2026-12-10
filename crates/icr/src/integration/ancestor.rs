//! Mutations of an ancestor that contains knowledge documents.
//!
//! Replacing a parent record must not change the knowledge inside it: that
//! would bypass the semantic operations. The replacement is compared with the
//! original at every knowledge path below the ancestor, and rejected on any
//! difference. Everything else in the ancestor may change.

use serde_json::Value;

use crate::integration::{IntegrationError, Mutation, document};

/// Applies `mutation` to `segments`, an ancestor of `knowledge_below`.
///
/// # Errors
///
/// Returns [`IntegrationError::UnauthorizedMutation`] when a replacement would
/// change knowledge, and [`IntegrationError::Rejected`] when the write fails.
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
                if document::get_at(&original, path) != document::get_at(&proposed, path) {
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
        Mutation::Remove => document::remove_at(candidate, segments)
            .map(|_| ())
            .map_err(|error| IntegrationError::Rejected {
                target: segments.join("/"),
                reason: error.to_string(),
            }),
        other => Err(IntegrationError::UnauthorizedMutation {
            target: segments.join("/"),
            mutation: format!("{other:?}"),
        }),
    }
}
