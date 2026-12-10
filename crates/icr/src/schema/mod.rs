//! One schema-generation mechanism for the Registry's structured boundaries.
//!
//! Schemars generates schemas; it is not a validator. The Registry generates
//! every committed schema from the canonical Rust representation through this
//! module, so a schema cannot drift from the type it describes. External
//! validation is a separate responsibility.

mod artifacts;
mod norte;

pub use artifacts::{SchemaError, committed, write_committed};
pub use norte::{DigestJson, ModelIdJson, ProviderIdJson, WireFamilyJson};

use schemars::{JsonSchema, Schema, generate::SchemaSettings};

/// The Registry's public JSON Schema dialect, spelled explicitly rather than
/// relying on Schemars' default, which may change.
#[must_use]
pub fn settings() -> SchemaSettings {
    SchemaSettings::draft2020_12()
}

/// The root schema of `T` in the Registry's dialect.
#[must_use]
pub fn schema_for<T: JsonSchema>() -> Schema {
    settings().into_generator().into_root_schema_for::<T>()
}

/// The root schema of `T`, as a JSON value.
///
/// # Errors
///
/// Returns a serialization error if the generated schema cannot be written as
/// JSON, which a valid schema never does.
pub fn schema_value_for<T: JsonSchema>() -> Result<serde_json::Value, serde_json::Error> {
    serde_json::to_value(schema_for::<T>())
}
