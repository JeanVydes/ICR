//! Schema annotations for shared Norte types that do not yet derive
//! `JsonSchema` at the pinned revision.
//!
//! These are not semantic types: nothing is constructed from them, and they
//! hold no value. Each implements `JsonSchema` describing exactly what the
//! existing Norte serializer writes, so the generated Registry schema keeps
//! referencing the real Norte type in Rust. When Norte implements
//! `JsonSchema` upstream, the annotations are deleted and the fields derive
//! directly.
//!
//! The descriptions mirror Norte's constructors at the pinned revision: name
//! identifiers are at most 128 bytes, and a digest is 32 bytes of SHA-256 in
//! lowercase hexadecimal. Tests round-trip real Norte values against them.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};

/// Declares a valueless type that describes one Norte wire representation.
macro_rules! annotation {
    ($name:ident, $label:literal, $description:literal, $min:literal, $max:literal, $pattern:literal) => {
        #[doc = $description]
        ///
        /// This type carries no value: it only describes the wire form of the
        /// corresponding Norte type for schema generation.
        #[derive(Debug)]
        pub struct $name;

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> {
                Cow::Borrowed(concat!($label, "Json"))
            }

            fn schema_id() -> Cow<'static, str> {
                Cow::Borrowed(concat!(module_path!(), "::", $label, "Json"))
            }

            fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
                schemars::json_schema!({
                    "type": "string",
                    "description": $description,
                    "minLength": $min,
                    "maxLength": $max,
                    "pattern": $pattern,
                })
            }
        }
    };
}

annotation!(
    ProviderIdJson,
    "ProviderId",
    "A Norte provider name, as written.",
    1,
    128,
    "^[a-z0-9\\-_/]+$"
);

annotation!(
    ModelIdJson,
    "ModelId",
    "A model identifier accepted by a provider, as written.",
    1,
    128,
    "^[A-Za-z0-9\\-_.:/@]+$"
);

annotation!(
    WireFamilyJson,
    "WireFamily",
    "A validated wire family name: ASCII letters, digits, '-', '_' or '.'.",
    1,
    128,
    "^[A-Za-z0-9\\-_.]+$"
);

annotation!(
    DigestJson,
    "Digest",
    "A 32-byte SHA-256 content hash in lowercase hexadecimal.",
    64,
    64,
    "^[0-9a-f]{64}$"
);
