//! Norte SDK integration probe, intentionally separate from raw observations.

use super::{SdkProbeReport, SubqProbeError};
use url::Url;

/// Executes the same synthetic generation through Norte's `OpenAI` Chat adapter.
/// This is intentionally separate from the direct raw HTTP probe.
///
/// # Errors
///
/// Returns a typed error when the adapter cannot be configured or the SDK
/// cannot consume the response stream.
pub async fn probe_subq_norte_chat(token: &str) -> Result<SdkProbeReport, SubqProbeError> {
    use futures_util::StreamExt;
    use norte_core::{
        Capabilities, Message, Modality, Model, ModelRef, ModelRequest, StreamAccumulator,
        StreamLimits, StreamingGranularity,
    };
    use norte_http::{Endpoint, WireAdapter};

    if token.trim().is_empty() {
        return Err(SubqProbeError::MissingCredential);
    }
    let mut profile = norte_openai::presets::openai_chat_preset()
        .and_then(|preset| preset.profile_with_key(token.to_owned()))
        .map_err(|_| SubqProbeError::Sdk)?;
    profile.provider = "subq".parse().map_err(|_| SubqProbeError::Sdk)?;
    profile.base_url = Url::parse("https://api.subq.ai/v1/").map_err(|_| SubqProbeError::Url)?;
    if !profile.endpoints.contains_key(&Endpoint::Inference) {
        return Err(SubqProbeError::Sdk);
    }
    let reference = ModelRef::new(
        profile.provider.clone(),
        "subq-savant-1.4".parse().map_err(|_| SubqProbeError::Sdk)?,
    );
    let capabilities = Capabilities::builder()
        .input(Modality::Text)
        .output(Modality::Text)
        .streaming(StreamingGranularity::Delta)
        .build();
    let adapter = norte_openai::OpenAiChat::new(reference.clone(), profile, capabilities)
        .map_err(|_| SubqProbeError::Sdk)?;
    let mut request = ModelRequest::new(
        reference,
        vec![Message::user("Reply with exactly ICR probe ok.")],
    );
    request.params.max_output_tokens = Some(32);
    request.limits = StreamLimits {
        max_part_bytes: 16_384,
        max_total_bytes: 32_768,
        max_parts: 16,
        max_continuity_bytes: 16_384,
    };
    let mut stream = adapter
        .stream(request)
        .await
        .map_err(|_| SubqProbeError::Sdk)?;
    let mut accumulator = StreamAccumulator::new(StreamLimits {
        max_part_bytes: 16_384,
        max_total_bytes: 32_768,
        max_parts: 16,
        max_continuity_bytes: 16_384,
    });
    while let Some(event) = stream.next().await {
        accumulator
            .apply(event.map_err(|_| SubqProbeError::Sdk)?)
            .map_err(|_| SubqProbeError::Sdk)?;
    }
    let result = accumulator.finish().map_err(|_| SubqProbeError::Sdk)?;
    Ok(SdkProbeReport {
        scope: "subq.ai/subq-savant-1.4/openai.chat".to_owned(),
        completed: true,
        output_parts: result.parts.len(),
        input_tokens: result.usage.input_tokens,
        output_tokens: result.usage.output_tokens,
    })
}
