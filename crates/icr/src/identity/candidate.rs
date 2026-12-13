//! The identity of an integrated candidate.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::identity::RevisionId;

/// The identity of an integrated candidate: its base revision and its content.
///
/// A candidate is identified by what it is, not by where it was stored: the
/// base revision says what it was built from and the digest says what it holds.
/// An approval binds to this identity, so a candidate changed after review is a
/// different candidate even if it keeps the same proposal id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateId {
    /// The Registry revision the candidate was integrated against.
    pub base: RevisionId,
    /// The canonical digest of the candidate dataset.
    #[serde(with = "digest_json")]
    pub digest: norte_core::Digest,
}

impl CandidateId {
    /// A candidate identity from its base and content digest.
    #[must_use]
    pub const fn new(base: RevisionId, digest: norte_core::Digest) -> Self {
        Self { base, digest }
    }
}

impl fmt::Display for CandidateId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@{}", self.base, self.digest)
    }
}

impl schemars::JsonSchema for CandidateId {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("CandidateId")
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed(concat!(module_path!(), "::CandidateId"))
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let revision = generator.subschema_for::<RevisionId>();
        schemars::json_schema!({
            "type": "object",
            "description": "The identity of an integrated candidate: its base revision and its canonical digest.",
            "properties": {
                "base": revision,
                "digest": { "type": "string", "description": "The canonical digest of the candidate dataset." }
            },
            "required": ["base", "digest"],
            "additionalProperties": false
        })
    }
}

/// Serializes a digest as its lowercase hex form.
mod digest_json {
    use serde::{Deserialize as _, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(
        digest: &norte_core::Digest,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&digest.to_hex())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<norte_core::Digest, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}
