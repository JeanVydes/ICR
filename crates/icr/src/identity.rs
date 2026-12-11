//! Validated identities for Registry-specific entities.
//!
//! Norte owns the identities of the inference vocabulary it models: a provider
//! name, the model id a provider accepts, a wire family. The Registry adds
//! identities for the concepts Norte does not have, such as a global model key
//! or an evidence source.
//!
//! Every identifier here follows one grammar, held in this module: a name is at
//! most [`MAX_IDENTIFIER_BYTES`] ASCII bytes, split on `/`, where each segment
//! starts with a lowercase letter or a digit and continues with lowercase
//! letters, digits, `-`, `_` or `.`. Traversal-like segments (`..`) are
//! therefore rejected, and a validated identifier is still not a filesystem
//! path until a separate mapping says so.
//!
//! The same grammar is used by construction, deserialization and JSON Schema
//! generation; a test checks that the schema pattern and the constructor agree.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An invalid Registry identifier.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("invalid registry identifier")]
pub struct InvalidIdentifier;

/// The longest accepted identifier, in bytes.
pub const MAX_IDENTIFIER_BYTES: usize = 192;

/// The separator between identifier segments.
const SEGMENT_SEPARATOR: char = '/';

/// The regular expression the generated schemas publish for an identifier.
///
/// It spells the same grammar as [`valid_segment`]: one or more segments of a
/// lowercase letter or digit followed by any number of lowercase letters,
/// digits, `-`, `_` or `.`. `maxLength` bounds the whole name.
const SCHEMA_PATTERN: &str = "^[a-z0-9][a-z0-9._-]*(/[a-z0-9][a-z0-9._-]*)*$";

/// Whether one `/`-separated segment is valid.
fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment.bytes().next().is_some_and(is_segment_first_byte)
        && segment.bytes().all(is_segment_byte)
}

/// Whether a byte may start a segment: a lowercase letter or a digit.
fn is_segment_first_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

/// Whether a byte may continue a segment.
fn is_segment_byte(byte: u8) -> bool {
    is_segment_first_byte(byte) || matches!(byte, b'-' | b'_' | b'.')
}

/// Validates an identifier against the shared grammar.
///
/// # Errors
///
/// Returns [`InvalidIdentifier`] when the value is empty, longer than
/// [`MAX_IDENTIFIER_BYTES`], or has an empty or invalid segment.
pub fn validate_name(value: &str) -> Result<(), InvalidIdentifier> {
    let valid = !value.is_empty()
        && value.len() <= MAX_IDENTIFIER_BYTES
        && value.split(SEGMENT_SEPARATOR).all(valid_segment);

    if valid {
        Ok(())
    } else {
        Err(InvalidIdentifier)
    }
}

/// The schema of one Registry identifier.
fn identifier_schema() -> schemars::Schema {
    schemars::json_schema!({
        "type": "string",
        "description": "A validated Registry identifier: lowercase ASCII segments separated by '/'.",
        "minLength": 1,
        "maxLength": MAX_IDENTIFIER_BYTES,
        "pattern": SCHEMA_PATTERN,
    })
}

macro_rules! registry_id {
    ($($name:ident => $doc:literal),+ $(,)?) => {
        $(
            #[doc = $doc]
            #[derive(
                Clone, Debug, PartialEq, Eq,
                PartialOrd, Ord, Hash,
                Serialize, Deserialize
            )]
            #[serde(try_from = "String")]
            pub struct $name(String);

            impl $name {
                /// Returns the validated identifier.
                #[must_use]
                pub fn as_str(&self) -> &str {
                    &self.0
                }
            }

            impl TryFrom<String> for $name {
                type Error = InvalidIdentifier;

                fn try_from(value: String) -> Result<Self, Self::Error> {
                    validate_name(&value)?;
                    Ok(Self(value))
                }
            }

            impl FromStr for $name {
                type Err = InvalidIdentifier;

                fn from_str(value: &str) -> Result<Self, Self::Err> {
                    Self::try_from(value.to_owned())
                }
            }

            impl AsRef<str> for $name {
                fn as_ref(&self) -> &str {
                    self.as_str()
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                    formatter.write_str(self.as_str())
                }
            }

            impl schemars::JsonSchema for $name {
                fn schema_name() -> std::borrow::Cow<'static, str> {
                    std::borrow::Cow::Borrowed(stringify!($name))
                }

                fn schema_id() -> std::borrow::Cow<'static, str> {
                    std::borrow::Cow::Borrowed(concat!(module_path!(), "::", stringify!($name)))
                }

                fn json_schema(
                    _generator: &mut schemars::SchemaGenerator,
                ) -> schemars::Schema {
                    identifier_schema()
                }
            }
        )+
    };
}

registry_id!(
    ModelKey => "Global Registry identity of a model.",
    OfferingId => "Identity of a provider offering.",
    SurfaceId => "Identity of a provider API surface.",
    ContractId => "Identity of a descriptive contract.",
    SourceId => "Identity of an evidence source.",
    SourceRevisionId => "Identity of a captured source revision.",
    ObservationId => "Identity of an experimental observation.",
    ProbeId => "Identity of a verification procedure.",
    SchemaId => "Identity of a registered schema.",
);

/// A Git object identifier.
///
/// Both hexadecimal widths are accepted because Git repositories may use
/// SHA-1 or SHA-256 object names. A Git revision is not a content digest:
/// [`norte_core::Digest`] identifies evidence bytes, while this identifies a
/// commit in a repository's history.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct RevisionId(String);

impl RevisionId {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RevisionId {
    type Error = InvalidRevisionId;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = matches!(value.len(), 40 | 64)
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'));
        if valid {
            Ok(Self(value))
        } else {
            Err(InvalidRevisionId)
        }
    }
}

impl FromStr for RevisionId {
    type Err = InvalidRevisionId;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value.to_owned())
    }
}

impl fmt::Display for RevisionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl schemars::JsonSchema for RevisionId {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("RevisionId")
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed(concat!(module_path!(), "::RevisionId"))
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A Git object identifier: 40 or 64 lowercase hexadecimal characters.",
            "anyOf": [
                { "pattern": "^[0-9a-f]{40}$" },
                { "pattern": "^[0-9a-f]{64}$" }
            ],
        })
    }
}

/// An invalid Git object identifier.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("invalid revision id: expected 40 or 64 lowercase hexadecimal characters")]
pub struct InvalidRevisionId;

mod candidate;
pub use candidate::CandidateId;
