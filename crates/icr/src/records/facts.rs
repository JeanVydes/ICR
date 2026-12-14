//! Evidence-bearing constraints for a single selected operation.
use super::selectors::{
    CacheKey, DecisionKind, Feature, FileScope, Layout, Parameter, Placement, SchemaPath, Strategy,
    ThinkingPolicy, UsageOption,
};
use crate::identity::ModelKey;
use norte::{Modality, ReasoningEffort};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU64;

/// One indivisible documented assertion, never a runtime entitlement.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OperationFact {
    /// Maximum accepted input, not the shared context.
    InputTokens {
        /// max.
        max: NonZeroU64,
    },
    /// Total operation context.
    ContextTokens {
        /// max.
        max: NonZeroU64,
    },
    /// One foreground output segment, not a total output ceiling.
    SegmentTokens {
        /// max.
        max: NonZeroU64,
    },
    /// Minimum requested output allowance.
    MinOutputTokens {
        /// min.
        min: NonZeroU64,
    },
    /// Extended batch output only with this beta selector.
    BatchOutputTokens {
        /// max.
        max: NonZeroU64,
        /// beta.
        beta: String,
    },
    /// Inclusive embedding width.
    EmbeddingDimensions {
        /// min.
        min: NonZeroU64,
        /// max.
        max: NonZeroU64,
    },
    /// Embedding input kinds; document restriction refers to PDF.
    EmbeddingInputs {
        /// modalities.
        modalities: Vec<Modality>,
        /// pdf only.
        pdf_only: bool,
    },
    /// Inclusive question count and optional wire layout.
    DecisionQuestions {
        /// min.
        min: NonZeroU64,
        /// max.
        max: NonZeroU64,
        /// layout.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layout: Option<Layout>,
    },
    /// Allowed number of options for the named question kinds.
    DecisionOptions {
        /// min.
        min: NonZeroU64,
        /// max.
        max: NonZeroU64,
        /// unique.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unique: Option<bool>,
        /// applies to.
        applies_to: Vec<DecisionKind>,
    },
    /// Documented question families, not concrete questions.
    DecisionKinds {
        /// kinds.
        kinds: Vec<DecisionKind>,
    },
    /// Maximum input images in a decision request.
    DecisionImages {
        /// max.
        max: NonZeroU64,
    },
    /// Named reasoning levels; disabling is independent.
    ReasoningEfforts {
        /// levels.
        levels: Vec<ReasoningEffort>,
    },
    /// Effort when left unspecified.
    DefaultEffort {
        /// level.
        level: ReasoningEffort,
    },
    /// Adaptive thinking policy with optional inclusive effort threshold.
    ThinkingPolicy {
        /// policy.
        policy: ThinkingPolicy,
        /// through.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        through: Option<ReasoningEffort>,
    },
    /// Whether this bound target can consume prior thinking from the source; never symmetric.
    PriorThinking {
        /// source.
        source: ModelKey,
        /// readable.
        readable: bool,
    },
    /// Scoped support; associated file services do not imply operation routes.
    Feature {
        /// feature.
        feature: Feature,
        /// supported.
        supported: bool,
    },
    /// Function calling requires this explicit reasoning selection.
    FunctionRequirement {
        /// reasoning.
        reasoning: RequiredReasoning,
    },
    /// Request features that cannot be combined.
    Incompatible {
        /// left.
        left: Parameter,
        /// right.
        right: Parameter,
    },
    /// Documented state-carrying pattern; never a credential or live token.
    Continuation {
        /// strategy.
        strategy: Strategy,
    },
    /// Preserve unmodified signatures at this placement.
    SignatureReplay {
        /// placement.
        placement: Placement,
        /// first parallel only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        first_parallel_only: Option<bool>,
    },
    /// Usage when the given streaming option is enabled.
    StreamUsage {
        /// option.
        option: UsageOption,
        /// aggregate before sentinel.
        aggregate_before_sentinel: bool,
        /// may be missing on interrupt.
        may_be_missing_on_interrupt: bool,
    },
    /// Location of structured output configuration, not proof of strictness.
    SchemaPlacement {
        /// path.
        path: SchemaPath,
    },
    /// Minimum eligible tokens and cache lifetimes; not a guaranteed hit.
    PromptCache {
        /// minimum tokens.
        minimum_tokens: NonZeroU64,
        /// default seconds.
        default_seconds: NonZeroU64,
        /// optional seconds.
        optional_seconds: NonZeroU64,
    },
    /// Bound on explicit prompt cache writes, with default lifetime and modes.
    CacheWrites {
        /// max.
        max: NonZeroU64,
        /// default seconds.
        default_seconds: NonZeroU64,
        /// automatic.
        automatic: bool,
        /// explicit.
        explicit: bool,
    },
    /// Cache keys, highest precedence first.
    CacheKeyOrder {
        /// keys.
        keys: Vec<CacheKey>,
    },
    /// Associated file-service limits, expressed in decimal gigabytes and hours.
    FileLimits {
        /// per file gb.
        per_file_gb: NonZeroU64,
        /// project gb.
        project_gb: NonZeroU64,
        /// retention hours.
        retention_hours: NonZeroU64,
    },
    /// Preview file-service limits, expressed in binary mebibytes.
    PreviewFileLimits {
        /// per file mib.
        per_file_mib: NonZeroU64,
        /// image mib.
        image_mib: NonZeroU64,
        /// scope.
        scope: FileScope,
    },
    /// Minimum required retention in days.
    RetentionDays {
        /// days.
        days: NonZeroU64,
    },
}

/// An explicit predicate, not a request default. Unlike a Norte reasoning
/// request, neither automatic selection nor a numeric budget satisfies it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum RequiredReasoning {
    /// Require explicit disabling; omission is insufficient.
    Disabled {},
}
impl From<RequiredReasoning> for norte::ReasoningRequest {
    fn from(_: RequiredReasoning) -> Self {
        Self::Disabled
    }
}
