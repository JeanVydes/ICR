//! Canonical JSON, used for every digest the Registry computes.
//!
//! This is a fully specified restricted representation, not an assumption
//! about `serde_json::Value::to_string()`:
//!
//! - strings are escaped as JSON requires (`"`, `\`, control characters), and
//!   everything else, including non-ASCII text, is written as UTF-8;
//! - numbers must be integers that fit an `i64`; a floating-point number or an
//!   out-of-range integer is rejected, because their JSON text is not unique;
//! - arrays keep their order, because it is meaningful;
//! - object keys are sorted by their UTF-8 byte order, recursively;
//! - duplicate object keys are impossible here: they are rejected when the
//!   document is parsed (see `registry::parse_unique`).
//!
//! Exact monetary amounts are not `JSON` numbers: when they are introduced they
//! use an explicit decimal string, so this representation never rounds them.

use std::{collections::BTreeMap, fmt::Write as _};

use serde_json::Value;

/// A value that has no canonical representation.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CanonicalError {
    /// A floating-point number has no unique JSON text.
    #[error("floating-point numbers are not canonical: {0}")]
    Float(serde_json::Number),
    /// An integer outside the exact `i64` range.
    #[error("integer outside the exact i64 range: {0}")]
    IntegerRange(serde_json::Number),
    /// Nested deeper than the accepted bound.
    #[error("value nests deeper than {limit} levels")]
    TooDeep {
        /// The depth limit.
        limit: usize,
    },
    /// A value could not be serialized to JSON.
    #[error("serializing a value: {message}")]
    Serialize {
        /// The serializer's message.
        message: String,
    },
    /// Canonical JSON text could not be read back.
    #[error("reading canonical JSON: {message}")]
    Decode {
        /// The parser's message.
        message: String,
    },
}

/// The greatest accepted nesting depth.
pub const MAX_DEPTH: usize = 128;

/// The canonical JSON text of `value`.
///
/// # Errors
///
/// Returns [`CanonicalError`] for a floating-point number, an out-of-range
/// integer, or nesting beyond [`MAX_DEPTH`].
pub fn canonical_json(value: &Value) -> Result<String, CanonicalError> {
    let mut output = String::new();
    write_value(value, 0, &mut output)?;
    Ok(output)
}

/// Appends the canonical text of `value` at `depth`.
fn write_value(value: &Value, depth: usize, output: &mut String) -> Result<(), CanonicalError> {
    if depth > MAX_DEPTH {
        return Err(CanonicalError::TooDeep { limit: MAX_DEPTH });
    }
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(true) => output.push_str("true"),
        Value::Bool(false) => output.push_str("false"),
        Value::Number(number) => {
            if number.is_f64() {
                return Err(CanonicalError::Float(number.clone()));
            }
            let Some(integer) = number.as_i64() else {
                return Err(CanonicalError::IntegerRange(number.clone()));
            };
            output.push_str(&integer.to_string());
        }
        Value::String(text) => write_string(text, output),
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_value(item, depth.saturating_add(1), output)?;
            }
            output.push(']');
        }
        Value::Object(fields) => {
            // `serde_json`'s map preserves insertion order, so sort explicitly.
            let ordered: BTreeMap<&String, &Value> = fields.iter().collect();
            output.push('{');
            for (index, (key, item)) in ordered.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_string(key, output);
                output.push(':');
                write_value(item, depth.saturating_add(1), output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

/// Appends `text` as a canonical JSON string.
///
/// JSON requires escaping only `"`, `\` and control characters; all other
/// text, including non-ASCII, is written as UTF-8.
fn write_string(text: &str, output: &mut String) {
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{8}' => output.push_str("\\b"),
            '\u{c}' => output.push_str("\\f"),
            control if control < '\u{20}' => {
                // Writing into the string cannot fail.
                let _ = write!(output, "\\u{:04x}", u32::from(control));
            }
            other => output.push(other),
        }
    }
    output.push('"');
}

/// A SHA-256 digest of canonical JSON.
///
/// # Errors
///
/// Returns [`CanonicalError`] when the value has no canonical form.
pub fn canonical_digest(value: &Value) -> Result<norte_core::Digest, CanonicalError> {
    Ok(norte_core::Digest::of(canonical_json(value)?.as_bytes()))
}
