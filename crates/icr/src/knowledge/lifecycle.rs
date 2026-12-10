//! Commercial and publication lifecycle of a provider, model or offering.
//!
//! This is Registry knowledge, not Norte's remote-job lifecycle: a model can be
//! `Deprecated` commercially while a submitted batch job is still `Running`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where an entity stands commercially or editorially.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    /// Available for ordinary use.
    Active,
    /// Available under preview conditions.
    Preview,
    /// Announced but not yet available.
    Announced,
    /// Still available but scheduled for retirement.
    Deprecated,
    /// No longer offered.
    Retired,
}
