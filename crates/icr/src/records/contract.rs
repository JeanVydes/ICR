//! Generation contracts and the tokens they count.

use std::collections::BTreeMap;

use norte::Modality;
use norte_types::{
    ReasoningFormat, ReasoningReplay, StreamFraming, StreamTermination, StreamUsageMode,
    ThinkingControl, ToolArgumentsFormat,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{identity::ContractId, knowledge::Knowledge};

/// A non-negative token count, bounded by the platform's `u64`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct TokenCount(u64);

impl TokenCount {
    /// A count of `value` tokens.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The count.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A reference to a descriptive contract.
pub type ContractReference = ContractId;

/// Whether each modality is accepted or produced.
pub type ModalityKnowledge = BTreeMap<Modality, Knowledge<bool>>;

/// What is known about tool use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ToolKnowledge {
    /// Whether tools can be called at all.
    pub calling: Knowledge<bool>,
    /// Whether several tools can be called in one turn.
    pub parallel_calls: Knowledge<bool>,
    /// How tool arguments are encoded.
    pub arguments: Knowledge<ToolArgumentsFormat>,
}

/// What is known about reasoning output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReasoningKnowledge {
    /// How reasoning is represented.
    pub format: Knowledge<ReasoningFormat>,
    /// When earlier reasoning must be sent back.
    pub replay: Knowledge<ReasoningReplay>,
    /// How thinking is controlled.
    pub control: Knowledge<ThinkingControl>,
}

/// What is known about streaming.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StreamingKnowledge {
    /// How the stream is framed.
    pub framing: Knowledge<StreamFraming>,
    /// How termination is signalled.
    pub termination: Knowledge<StreamTermination>,
    /// How usage is reported.
    pub usage: Knowledge<StreamUsageMode>,
}

/// Known generation limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerationLimits {
    /// The context window, when known.
    pub context_window: Knowledge<TokenCount>,
    /// The maximum output tokens, when known.
    pub max_output_tokens: Knowledge<TokenCount>,
}

/// The generation capabilities of a contract.
///
/// Every field composes a value Norte already models with the Registry's
/// evidence wrapper; no inference vocabulary is redefined here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerationContract {
    /// Accepted input modalities.
    pub input: ModalityKnowledge,
    /// Produced output modalities.
    pub output: ModalityKnowledge,
    /// Tool use.
    pub tools: ToolKnowledge,
    /// Reasoning behavior.
    pub reasoning: ReasoningKnowledge,
    /// Streaming behavior.
    pub streaming: StreamingKnowledge,
    /// Limits.
    pub limits: GenerationLimits,
}
