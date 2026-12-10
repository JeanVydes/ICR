//! Mapping Norte operations onto its protocol route vocabulary.

use norte_types::InferenceOperation;

/// The endpoint a Norte operation is routed through, when it has one.
///
/// `InferenceOperation` is `#[non_exhaustive]`, so a new Norte operation must
/// not be silently routed to the inference endpoint: it returns `None` until
/// this mapping explicitly describes it. `Generation` and `Inference` both map
/// to the inference route because that is literally what it is.
#[must_use]
pub fn route_endpoint(operation: InferenceOperation) -> Option<norte_types::Endpoint> {
    match operation {
        InferenceOperation::Generation => Some(norte_types::Endpoint::Inference),
        InferenceOperation::Embeddings => Some(norte_types::Endpoint::Embedding),
        InferenceOperation::CountTokens => Some(norte_types::Endpoint::CountTokens),
        InferenceOperation::Batch => Some(norte_types::Endpoint::BatchSubmit),
        InferenceOperation::Realtime => Some(norte_types::Endpoint::Realtime),
        InferenceOperation::Rerank => Some(norte_types::Endpoint::Rerank),
        InferenceOperation::ImageGeneration => Some(norte_types::Endpoint::ImageGeneration),
        InferenceOperation::ImageEditing => Some(norte_types::Endpoint::ImageEditing),
        InferenceOperation::Transcription => Some(norte_types::Endpoint::SpeechRecognition),
        InferenceOperation::SpeechSynthesis => Some(norte_types::Endpoint::SpeechSynthesis),
        InferenceOperation::AudioGeneration => Some(norte_types::Endpoint::AudioGeneration),
        InferenceOperation::MusicGeneration => Some(norte_types::Endpoint::MusicGeneration),
        InferenceOperation::VideoGeneration => Some(norte_types::Endpoint::VideoGeneration),
        InferenceOperation::VideoEditing => Some(norte_types::Endpoint::VideoOperation),
        InferenceOperation::Moderation => Some(norte_types::Endpoint::Moderation),
        InferenceOperation::Classification => Some(norte_types::Endpoint::Classification),
        InferenceOperation::Decision => Some(norte_types::Endpoint::Decision),
        // A future operation has no route here until it is added explicitly.
        _ => None,
    }
}
