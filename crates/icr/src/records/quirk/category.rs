use norte_types::Quirk;

/// Semantic category of a protocol deviation, independent of its payload.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize,
)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum QuirkCategory {
    /// Stream usage reporting.
    NoStreamUsage,
    /// Prompt cache key support.
    NoPromptCacheKey,
    /// Prompt cache breakpoint support.
    NoPromptCacheBreakpoints,
    /// Developer-role support.
    NoDeveloperRole,
    /// Assistant content requirement.
    AssistantContentRequired,
    /// Tool result name requirement.
    ToolResultNameRequired,
    /// Maximum-token request field.
    MaxTokensField,
    /// Thinking-control encoding.
    ThinkingControl,
    /// Reasoning-effort mapping.
    ReasoningEffortMap,
    /// Reasoning representation.
    ReasoningFormat,
    /// Reasoning replay behavior.
    ReasoningReplay,
    /// Tool-call index behavior.
    ToolCallIndexOptional,
    /// Tool-call argument encoding.
    ToolCallArgumentsFormat,
    /// Tool-call continuity field.
    ToolCallContinuityField,
    /// Stream framing.
    StreamFraming,
    /// Stream termination.
    StreamTermination,
    /// Stream usage mode.
    StreamUsageMode,
    /// Usage field aliases.
    UsageFieldAliases,
    /// Media reference behavior.
    MediaByReference,
    /// System prompt message placement.
    SystemPromptInMessages,
    /// Seed support.
    NoSeed,
    /// Stop-sequence support.
    NoStopSequences,
    /// Moderation category verdicts.
    ModerationCategoryVerdictsOnly,
    /// Ranking result envelope.
    RankingResultsEnvelope,
    /// Ranking metered metadata.
    RankingMeteredMetadata,
    /// Host-defined behavior.
    Host,
}

type CategoryPredicate = fn(&Quirk) -> bool;

const CATEGORIES: &[(CategoryPredicate, QuirkCategory)] = &[
    (
        |quirk| matches!(quirk, Quirk::NoStreamUsage),
        QuirkCategory::NoStreamUsage,
    ),
    (
        |quirk| matches!(quirk, Quirk::NoPromptCacheKey),
        QuirkCategory::NoPromptCacheKey,
    ),
    (
        |quirk| matches!(quirk, Quirk::NoPromptCacheBreakpoints),
        QuirkCategory::NoPromptCacheBreakpoints,
    ),
    (
        |quirk| matches!(quirk, Quirk::NoDeveloperRole),
        QuirkCategory::NoDeveloperRole,
    ),
    (
        |quirk| matches!(quirk, Quirk::AssistantContentRequired),
        QuirkCategory::AssistantContentRequired,
    ),
    (
        |quirk| matches!(quirk, Quirk::ToolResultNameRequired),
        QuirkCategory::ToolResultNameRequired,
    ),
    (
        |quirk| matches!(quirk, Quirk::MaxTokensField(_)),
        QuirkCategory::MaxTokensField,
    ),
    (
        |quirk| matches!(quirk, Quirk::ThinkingControl(_)),
        QuirkCategory::ThinkingControl,
    ),
    (
        |quirk| matches!(quirk, Quirk::ReasoningEffortMap(_)),
        QuirkCategory::ReasoningEffortMap,
    ),
    (
        |quirk| matches!(quirk, Quirk::ReasoningFormat(_)),
        QuirkCategory::ReasoningFormat,
    ),
    (
        |quirk| matches!(quirk, Quirk::ReasoningReplay(_)),
        QuirkCategory::ReasoningReplay,
    ),
    (
        |quirk| matches!(quirk, Quirk::ToolCallIndexOptional),
        QuirkCategory::ToolCallIndexOptional,
    ),
    (
        |quirk| matches!(quirk, Quirk::ToolCallArgumentsFormat(_)),
        QuirkCategory::ToolCallArgumentsFormat,
    ),
    (
        |quirk| matches!(quirk, Quirk::ToolCallContinuityField { .. }),
        QuirkCategory::ToolCallContinuityField,
    ),
    (
        |quirk| matches!(quirk, Quirk::StreamFraming(_)),
        QuirkCategory::StreamFraming,
    ),
    (
        |quirk| matches!(quirk, Quirk::StreamTermination(_)),
        QuirkCategory::StreamTermination,
    ),
    (
        |quirk| matches!(quirk, Quirk::StreamUsageMode(_)),
        QuirkCategory::StreamUsageMode,
    ),
    (
        |quirk| matches!(quirk, Quirk::UsageFieldAliases { .. }),
        QuirkCategory::UsageFieldAliases,
    ),
    (
        |quirk| matches!(quirk, Quirk::MediaByReference),
        QuirkCategory::MediaByReference,
    ),
    (
        |quirk| matches!(quirk, Quirk::SystemPromptInMessages),
        QuirkCategory::SystemPromptInMessages,
    ),
    (
        |quirk| matches!(quirk, Quirk::NoSeed),
        QuirkCategory::NoSeed,
    ),
    (
        |quirk| matches!(quirk, Quirk::NoStopSequences),
        QuirkCategory::NoStopSequences,
    ),
    (
        |quirk| matches!(quirk, Quirk::ModerationCategoryVerdictsOnly),
        QuirkCategory::ModerationCategoryVerdictsOnly,
    ),
    (
        |quirk| matches!(quirk, Quirk::RankingResultsEnvelope),
        QuirkCategory::RankingResultsEnvelope,
    ),
    (
        |quirk| matches!(quirk, Quirk::RankingMeteredMetadata),
        QuirkCategory::RankingMeteredMetadata,
    ),
    (
        |quirk| matches!(quirk, Quirk::Host { .. }),
        QuirkCategory::Host,
    ),
];

/// Returns the legacy numeric category index, if `quirk` is recognized.
#[must_use]
pub fn quirk_category(quirk: &Quirk) -> Option<usize> {
    CATEGORIES.iter().position(|(matches, _)| matches(quirk))
}

/// Returns the semantic category of `quirk`, if it is recognized.
#[must_use]
pub fn semantic_quirk_category(quirk: &Quirk) -> Option<QuirkCategory> {
    CATEGORIES
        .iter()
        .find_map(|(matches, category)| matches(quirk).then_some(*category))
}
