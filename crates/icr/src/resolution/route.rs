//! Mapping Norte operations onto its protocol route vocabulary.

use norte_types::InferenceOperation;

/// The endpoint a Norte operation is routed through.
#[must_use]
pub fn route_endpoint(operation: InferenceOperation) -> norte_types::Endpoint {
    match operation {
        InferenceOperation::Embeddings => norte_types::Endpoint::Embedding,
        InferenceOperation::CountTokens => norte_types::Endpoint::CountTokens,
        InferenceOperation::Batch => norte_types::Endpoint::BatchSubmit,
        InferenceOperation::Realtime => norte_types::Endpoint::Realtime,
        InferenceOperation::Rerank => norte_types::Endpoint::Rerank,
        InferenceOperation::ImageGeneration => norte_types::Endpoint::ImageGeneration,
        InferenceOperation::ImageEditing => norte_types::Endpoint::ImageEditing,
        InferenceOperation::Transcription => norte_types::Endpoint::SpeechRecognition,
        InferenceOperation::SpeechSynthesis => norte_types::Endpoint::SpeechSynthesis,
        InferenceOperation::AudioGeneration => norte_types::Endpoint::AudioGeneration,
        InferenceOperation::MusicGeneration => norte_types::Endpoint::MusicGeneration,
        InferenceOperation::VideoGeneration => norte_types::Endpoint::VideoGeneration,
        InferenceOperation::VideoEditing => norte_types::Endpoint::VideoOperation,
        InferenceOperation::Moderation => norte_types::Endpoint::Moderation,
        InferenceOperation::Classification => norte_types::Endpoint::Classification,
        InferenceOperation::Decision => norte_types::Endpoint::Decision,
        // Generation is the inference route, and Norte's operation enum is
        // non-exhaustive: an operation with no dedicated route is described by
        // that same route.
        _ => norte_types::Endpoint::Inference,
    }
}
