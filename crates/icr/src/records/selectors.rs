//! Selectors for non-executable documented constraints.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
/// Layout selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Ordered.
    Ordered,
    /// Keyed.
    Keyed,
}
/// Decision Kind selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    /// Predicate.
    Predicate,
    /// Choice.
    Choice,
    /// Score.
    Score,
    /// Noul.
    Noul,
}
/// Thinking Policy selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingPolicy {
    /// Always On.
    AlwaysOn,
    /// Between Tools Only.
    BetweenToolsOnly,
    /// Disable Allowed.
    DisableAllowed,
}
/// Feature selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// Reasoning Disabled.
    ReasoningDisabled,
    /// Persistent reasoning requires effort omission; omission alone is insufficient.
    PersistentRequiresOmittedEffort,
    /// Refusal Answer.
    RefusalAnswer,
    /// Image File Ids.
    ImageFileIds,
    /// Tool Output Requires Call Id.
    ToolOutputRequiresCallId,
    /// Prompt Cache Key.
    PromptCacheKey,
    /// Forced Tool Choice.
    ForcedToolChoice,
    /// User File Download.
    UserFileDownload,
    /// Downloadable Generated Files.
    DownloadableGeneratedFiles,
    /// Workspace Files.
    WorkspaceFiles,
    /// Structured Output Streaming.
    StructuredOutputStreaming,
    /// Tool Choice Auto.
    ToolChoiceAuto,
    /// Tool Choice None.
    ToolChoiceNone,
    /// Output Includes Reasoning.
    OutputIncludesReasoning,
    /// Zero Output Usage.
    ZeroOutputUsage,
    /// Shared Context.
    SharedContext,
    /// Implicit Cache.
    ImplicitCache,
    /// Explicit Cache.
    ExplicitCache,
    /// Batch.
    Batch,
    /// History.
    History,
    /// Direct Storage Uri.
    DirectStorageUri,
    /// Text Only Instructions.
    TextOnlyInstructions,
    /// Ordered Parallel Results.
    OrderedParallelResults,
    /// Embedding Task Type.
    EmbeddingTaskType,
    /// Aggregate Single Content.
    AggregateSingleContent,
}
/// Parameter selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Parameter {
    /// Previous Response Id.
    PreviousResponseId,
    /// Conversation.
    Conversation,
    /// Json Schema.
    JsonSchema,
    /// Citations.
    Citations,
    /// Prefill.
    Prefill,
}
/// Strategy selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// Stored Response Id.
    StoredResponseId,
    /// Stateless Encrypted Items.
    StatelessEncryptedItems,
    /// Full Messages.
    FullMessages,
    /// Last Reasoning Before Assistant.
    LastReasoningBeforeAssistant,
}
/// Placement selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// Original Part.
    OriginalPart,
    /// Tool Turn Blocks.
    ToolTurnBlocks,
}
/// Usage Option selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum UsageOption {
    /// Include Usage.
    IncludeUsage,
}
/// Schema Path selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SchemaPath {
    /// Nested response schema on a generation configuration.
    #[serde(rename = "generationConfig.responseFormat.text.schema")]
    GenerationResponseSchema,
    /// Response formatting in output configuration.
    #[serde(rename = "output_config.format")]
    OutputConfigFormat,
    /// Response Format Json Schema.
    #[serde(rename = "response_format.json_schema")]
    ResponseFormatJsonSchema,
    /// Text Format.
    #[serde(rename = "text.format")]
    TextFormat,
}
/// Cache Key selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CacheKey {
    /// Prompt Cache Key.
    PromptCacheKey,
    /// Session identifier header.
    #[serde(rename = "x-session-id")]
    XSessionId,
    /// Conversation Id.
    ConversationId,
}
/// File Scope selector for an operation fact.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FileScope {
    /// Organization.
    Organization,
}
