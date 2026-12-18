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

/// The category index used to group assertions by quirk variant.
pub(super) fn category_index(quirk: &Quirk) -> QuirkCategory {
    category_of(quirk)
}

/// The category of `quirk`, independent of its payload.
#[must_use]
pub fn quirk_category(quirk: &Quirk) -> Option<QuirkCategory> {
    Some(category_of(quirk))
}

fn category_of(quirk: &Quirk) -> QuirkCategory {
    match quirk {
        Quirk::NoStreamUsage => QuirkCategory::NoStreamUsage,
        Quirk::NoPromptCacheKey => QuirkCategory::NoPromptCacheKey,
        Quirk::NoPromptCacheBreakpoints => QuirkCategory::NoPromptCacheBreakpoints,
        Quirk::NoDeveloperRole => QuirkCategory::NoDeveloperRole,
        Quirk::AssistantContentRequired => QuirkCategory::AssistantContentRequired,
        Quirk::ToolResultNameRequired => QuirkCategory::ToolResultNameRequired,
        Quirk::MaxTokensField(_) => QuirkCategory::MaxTokensField,
        Quirk::ThinkingControl(_) => QuirkCategory::ThinkingControl,
        Quirk::ReasoningEffortMap(_) => QuirkCategory::ReasoningEffortMap,
        Quirk::ReasoningFormat(_) => QuirkCategory::ReasoningFormat,
        Quirk::ReasoningReplay(_) => QuirkCategory::ReasoningReplay,
        Quirk::ToolCallIndexOptional => QuirkCategory::ToolCallIndexOptional,
        Quirk::ToolCallArgumentsFormat(_) => QuirkCategory::ToolCallArgumentsFormat,
        Quirk::ToolCallContinuityField { .. } => QuirkCategory::ToolCallContinuityField,
        Quirk::StreamFraming(_) => QuirkCategory::StreamFraming,
        Quirk::StreamTermination(_) => QuirkCategory::StreamTermination,
        Quirk::StreamUsageMode(_) => QuirkCategory::StreamUsageMode,
        Quirk::UsageFieldAliases { .. } => QuirkCategory::UsageFieldAliases,
        Quirk::MediaByReference => QuirkCategory::MediaByReference,
        Quirk::SystemPromptInMessages => QuirkCategory::SystemPromptInMessages,
        Quirk::NoSeed => QuirkCategory::NoSeed,
        Quirk::NoStopSequences => QuirkCategory::NoStopSequences,
        Quirk::ModerationCategoryVerdictsOnly => QuirkCategory::ModerationCategoryVerdictsOnly,
        Quirk::RankingResultsEnvelope => QuirkCategory::RankingResultsEnvelope,
        Quirk::RankingMeteredMetadata => QuirkCategory::RankingMeteredMetadata,
        Quirk::Host { .. } => QuirkCategory::Host,
    }
}
