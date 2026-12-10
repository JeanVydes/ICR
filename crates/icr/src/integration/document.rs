//! Navigation over the canonical JSON document of a validated Registry.
//!
//! A candidate is a full Registry document with typed mutations applied at
//! canonical addresses. It is only accepted after it is parsed back into a
//! `Registry` and re-validated, so navigation never has to enforce domain
//! invariants itself.

use serde_json::Value;

/// The value at `segments`, if every step exists.
#[must_use]
pub fn get_at<'a>(document: &'a Value, segments: &[String]) -> Option<&'a Value> {
    let mut current = document;
    for segment in segments {
        current = match current {
            Value::Object(fields) => fields.get(segment)?,
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return None,
        };
    }
    Some(current)
}

/// Sets the value at `segments`.
///
/// The parent must already exist: a missing intermediate step is an error, not
/// something this function creates. Existing object keys are replaced and
/// existing array indices are overwritten; no array is grown.
///
/// # Errors
///
/// Returns [`NavigationError::MissingParent`] when an intermediate step does
/// not exist, or [`NavigationError::NotAContainer`] when one is a scalar.
pub fn set_at(
    document: &mut Value,
    segments: &[String],
    value: Value,
) -> Result<(), NavigationError> {
    let (last, parent) = segments
        .split_last()
        .ok_or(NavigationError::MissingParent)?;
    let container = get_at_mut(document, parent).ok_or(NavigationError::MissingParent)?;
    match container {
        Value::Object(fields) => {
            fields.insert(last.clone(), value);
            Ok(())
        }
        Value::Array(items) => {
            let index = last
                .parse::<usize>()
                .map_err(|_| NavigationError::NotAContainer)?;
            match items.get_mut(index) {
                Some(slot) => {
                    *slot = value;
                    Ok(())
                }
                None => Err(NavigationError::MissingParent),
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            Err(NavigationError::NotAContainer)
        }
    }
}

/// Removes the value at `segments`, returning it.
///
/// # Errors
///
/// Returns [`NavigationError::MissingParent`] when the path does not exist.
pub fn remove_at(document: &mut Value, segments: &[String]) -> Result<Value, NavigationError> {
    let (last, parent) = segments
        .split_last()
        .ok_or(NavigationError::MissingParent)?;
    let container = get_at_mut(document, parent).ok_or(NavigationError::MissingParent)?;
    match container {
        Value::Object(fields) => fields.remove(last).ok_or(NavigationError::MissingParent),
        Value::Array(items) => {
            let index = last
                .parse::<usize>()
                .map_err(|_| NavigationError::MissingParent)?;
            if index < items.len() {
                Ok(items.remove(index))
            } else {
                Err(NavigationError::MissingParent)
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            Err(NavigationError::NotAContainer)
        }
    }
}

/// The mutable value at `segments`, if every step exists.
fn get_at_mut<'a>(document: &'a mut Value, segments: &[String]) -> Option<&'a mut Value> {
    let mut current = document;
    for segment in segments {
        current = match current {
            Value::Object(fields) => fields.get_mut(segment)?,
            Value::Array(items) => items.get_mut(segment.parse::<usize>().ok()?)?,
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return None,
        };
    }
    Some(current)
}

/// Why a path could not be navigated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NavigationError {
    /// An intermediate step does not exist.
    #[error("the path does not exist in the document")]
    MissingParent,
    /// An intermediate step is not an object or array.
    #[error("the path crosses a scalar value")]
    NotAContainer,
}
