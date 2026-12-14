# Anthropic direct Claude API: supported intersection and differences

These are documentary claims, not observations, credentials or a guarantee of access. See [model-coverage.json](anthropic-model-coverage.json) for URLs, digests and sections. The shared Messages contract establishes only the intersection.

| Model | Default effort | Adaptive thinking | Other models in this set whose prior thinking this model can read on Claude API | Extended Batch output |
|---|---|---|---|---|
| Fable 5.2 | high | always on | Opus, Sonnet, Haiku | not listed |
| Opus 5.5 | medium | always on | Sonnet, Haiku | 300K beta |
| Sonnet 5.5 | high | cannot disable; between_tools at high or below suppresses up-front thinking only | Haiku | 300K beta |
| Haiku 5.5 | medium | disabled accepted at high or below | none | 300K beta |

Each model's Capabilities table establishes text and image inputs, text output, 1M context and 128K standard maximum output. Context is not an input allowance. The Output limits table and Batch Extended output (beta) restrict 300K to qualifying Batch requests with output-300k-2026-03-24. Fable's Good to know rejects forced tool choice (any or tool), requires 30-day retention and restricts legacy ZDR absent express authorization. Tool support does not establish arbitrary tool selection.

Return all thinking blocks from the tool-call response unchanged, including opaque signatures. Preserved thinking and cross-model readability are separate. The compatibility matrix is directional, restricted to these versions and deployment. SDK 0.1.0 ThinkingControl does not capture adaptive defaults, conditional disablement or the partial between-tools mode. Do not map this gap to a budget, no control or an unconditional toggle.

Messages JSON Schema output via output_config.format applies to all four models, including streaming. Direct output constraints do not constrain reasoning, tool calls or results. Strict tool inputs imply neither a separate strict response switch nor a separate JSON-object mode. Check stop reason before parsing: refusal and truncation can violate the schema. Citations and message prefilling are incompatible. The documented subset of JSON Schema, grammar complexity and combined request limits still apply.

Prompt caching requires at least 512 tokens per listed model, not a guaranteed hit. Standard five-minute and optional one-hour policies differ. Files is a workspace-level API. Upload, list, metadata retrieval, deletion and conditional download are documented. Only downloadable generated files can be downloaded, not user uploads. The current API needs no beta header; the legacy beta header selects older response shapes.

This coverage ledger is not an invocation descriptor. Missing Files routes, caching, directional replay, tool-choice constraints, retention terms and conditional Batch limits need typed coverage before clients can rely on them. No Bedrock or hosted-deployment parity is implied.

## Verified registry delta

| Metric | Previous audited candidate | This candidate |
| --- | ---: | ---: |
| Contracts | 1 | 1 |
| Models | 4 | 4 |
| Surfaces | 1 | 1 |
| Operation descriptions | 3 | 3 |
| Explicit wire/generation values: established | 20 | 21 |
| Explicit wire/generation values: unknown | 1 | 3 |
| Explicit wire/generation values: disputed | 0 | 0 |

Counts include only explicit wire/generation Knowledge values; missing fields and out-of-scope models are not represented by the count. No completeness or provider behavior is inferred from it.

Models: `anthropic/claude-fable-5-2`, `anthropic/claude-haiku-5-5`, `anthropic/claude-opus-5-5`, `anthropic/claude-sonnet-5-5`.

Surfaces: `anthropic/messages`.
