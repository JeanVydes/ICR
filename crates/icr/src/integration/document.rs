//! Navigation over the canonical JSON document of a validated Registry.
//!
//! A candidate is a full Registry document with typed mutations applied at
//! canonical addresses. It is only accepted after it is parsed back into a
//! `Registry` and re-validated, so navigation never has to enforce domain
//! invariants itself.
//!
//! An object member is addressed by its literal name, whatever it looks like.
//! An array element is addressed by its index in the canonical grammar of
//! [`parse_index`], so one element never has two addresses.

use serde_json::Value;

/// The value at `segments`, if every step exists.
///
/// Array steps must be canonical indices; an object step is a literal member
/// name.
#[must_use]
pub fn get_at<'a>(document: &'a Value, segments: &[String]) -> Option<&'a Value> {
    let mut current = document;
    for segment in segments {
        current = match current {
            Value::Object(fields) => fields.get(segment)?,
            Value::Array(items) => items.get(parse_index(segment)?)?,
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
/// not exist, [`NavigationError::NotAContainer`] when one is a scalar, and
/// [`NavigationError::InvalidIndex`] when an array step is not a canonical
/// index.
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
            let index = parse_index(last).ok_or_else(|| NavigationError::InvalidIndex {
                segment: last.clone(),
            })?;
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
/// Returns [`NavigationError::MissingParent`] when the path does not exist, and
/// [`NavigationError::InvalidIndex`] when an array step is not a canonical
/// index.
pub fn remove_at(document: &mut Value, segments: &[String]) -> Result<Value, NavigationError> {
    let (last, parent) = segments
        .split_last()
        .ok_or(NavigationError::MissingParent)?;
    let container = get_at_mut(document, parent).ok_or(NavigationError::MissingParent)?;
    match container {
        Value::Object(fields) => fields.remove(last).ok_or(NavigationError::MissingParent),
        Value::Array(items) => {
            let index = parse_index(last).ok_or_else(|| NavigationError::InvalidIndex {
                segment: last.clone(),
            })?;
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
            Value::Array(items) => items.get_mut(parse_index(segment)?)?,
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return None,
        };
    }
    Some(current)
}

/// An array index in its canonical form, or `None`.
///
/// An index is `0` or a non-zero ASCII digit followed by more ASCII digits:
/// `00`, `01`, `+0` and `-0` are not indices, and neither is non-ASCII text.
/// Only array steps use this grammar. An object member is addressed by its
/// literal name, so `"00"` remains a valid key even though it is never an
/// index, and two spellings of one index never address two elements.
#[must_use]
pub fn parse_index(segment: &str) -> Option<usize> {
    let bytes = segment.as_bytes();
    let first = *bytes.first()?;
    if !first.is_ascii_digit() || (first == b'0' && bytes.len() > 1) {
        return None;
    }
    if !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    segment.parse::<usize>().ok()
}

/// Why a path could not be navigated.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NavigationError {
    /// An intermediate step does not exist.
    #[error("the path does not exist in the document")]
    MissingParent,
    /// An intermediate step is not an object or array.
    #[error("the path crosses a scalar value")]
    NotAContainer,
    /// An array step is not a canonical index.
    #[error("the array index is not canonical: {segment}")]
    InvalidIndex {
        /// The offending segment.
        segment: String,
    },
}
