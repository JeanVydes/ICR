# Google coverage and limits

The three previous model IDs and four contracts remain scoped to their own routes. Documentation only: no live calls, account entitlement or regional guarantee.

## Hydrogen: GenerateContent, not Interactions

Starting from 9b3c1ee, Developer adds unary and streaming, text output, SSE selected explicitly with `alt=sse`, function calling, parallel calls, JSON object arguments, signature replay across model turns, unified context and schema-constrained JSON. Cloud global adds both execution modes, text/image/audio/video/document input, text output, tools including parallel calls, JSON object arguments, replay and unified context. Its v1 stream transport is not assumed to default to SSE.

The [Developer guide](https://aistudio.google.com/docs/whats-new-gemini-4-hydrogen#migrate-from-gemini-3-8-flash) and [Cloud guide](https://docs.cloud.google.com/gemini/platform/models/guides/gemini-4-hydrogen#parameters-and-function-calling) require original parts and opaque signatures to be preserved across turns. Do not copy the signature to sibling calls. Cloud requires all parallel calls together followed by results in matching order with the right names and IDs. The replay enum describes when, not the part encoding or error policy. Thinking levels are low, medium, high (default), xhigh; minimal is invalid. A binary control or token budget is not equivalent.

The [Developer](https://aistudio.google.com/docs/models/gemini-4-hydrogen) and [Cloud](https://docs.cloud.google.com/gemini/platform/models/gemini/4-hydrogen) cards independently specify 1,048,576 shared input, thinking and output tokens. One foreground segment is capped at 65,536. Longer decode requires continuation and remaining capacity. Cloud continuation tokens require v1beta1, not the registered v1. No unconditional output ceiling captures both. Candidate finish reasons and usage examples do not establish stream-wide termination or delta/snapshot accounting.

[Developer JSON Schema](https://aistudio.google.com/docs/structured-output?generate-content=true#recipe) explicitly targets Hydrogen GenerateContent. REST uses JSON MIME with generationConfig.responseFormat.text.schema. Unsupported properties may be ignored, complex schemas rejected. Support does not mean full draft compliance. [Cloud structured output](https://docs.cloud.google.com/gemini/platform/models/capabilities/control-generated-output) describes a Gemini Schema subset; identical JSON Schema mode is not established.

## Non-generation and conditional evidence

- [Embedding 2](https://aistudio.google.com/docs/models/gemini-embedding-2#gemini-embedding-2): unary embedContent; text, images, video, audio and PDFs; 8,192 input tokens, 128–3,072 vector dimensions. 768/1,536/3,072 are recommendations only.
- [Decision 1](https://aistudio.google.com/docs/decisions-api#limits): unary Developer v1beta. A keyed map of 1–1,000 questions over shared text or multimodal inputs, bounded by 262,144 tokens. Instructions are text only. Noul, choice and score judgments, 2–255 options or levels for choice and score. No direct gs://, history, context cache or Batch.
- Both Hydrogen cards document Batch and implicit caching; no Hydrogen Live or explicit context caching. Batch is not an interactive mode. [Developer Files](https://aistudio.google.com/docs/files#usage-info) is separate: 2 GB/file, 20 GB/project, 48-hour retention; user-uploaded files cannot be downloaded as generated assets.

Specialized limits, conditional budgets, part placement, schema-subset restrictions and additional services in these notes are documentary findings, not typed guarantees beyond the materialized fields. Do not infer unsupported from omitted.

## Resolution checks for the final campaign

Compared with `36fc203`, `operation_description.facts` now exposes 31
additional evidence-bound facts, isolated by operation and offering. Check
the claim's state and evidence before applying it. A missing flag is not a
negative result.

| Operation | What a consumer can act on | What not to infer |
| --- | --- | --- |
| Hydrogen, Developer | Shared context; foreground segments up to 65,536 tokens; low, medium, high (default), xhigh; implicit cache only; retain a signature on the original part. Supply the schema at `generationConfig.responseFormat.text.schema`. | Do not move signatures to siblings or infer Cloud-only validation rules. |
| Hydrogen, Cloud global v1 | As separately documented in the [Cloud guide](https://docs.cloud.google.com/gemini/platform/models/guides/gemini-4-hydrogen#parameters-and-function-calling): only the first parallel call carries the signature. Preserve all calls as one group, followed by matching results in order. | Neither unrestricted continuation on v1 nor SSE by default. |
| Embedding 2, Developer | 8,192 input tokens, 128–3,072 dimensions, text/image/audio/video/PDF. Multiple parts of one content aggregate into one embedding. Omit the task_type parameter. | Not an exhaustive list of allowed encodings. Different Content objects and batch calls are not the same as multiple parts of one Content. |
| Decision 1, Developer | Keyed 1–1,000 questions within 262,144 tokens. Noul, choice, score; 2–255 options or levels for choice and score. Text instructions only. No history blocks, direct Cloud Storage URI, Batch or context caching. | Multimodal shared input does not authorize media in question instructions. |

[Embedding restrictions](https://aistudio.google.com/docs/embeddings#supported-modalities)
also include 6 images, 180 seconds of audio, 120 seconds of video and a
single PDF of at most 6 pages. These per-media limits remain documentary.
The [aggregation rules](https://aistudio.google.com/docs/embeddings#embedding-aggregation)
apply to input structure; prompt instructions for text-only tasks are not an
API parameter. No inferred state for unverified streaming accounting: a
candidate finish reason, including a possible continuation, does not establish
a mandatory final frame, and a usage field does not define incremental or
cumulative semantics.
