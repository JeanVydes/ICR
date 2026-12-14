# OpenAI campaign: coverage and limits

This is a documentation snapshot, not a discovery response, entitlement test or live inference trace. The [catalog index](https://developers.openai.com/api/docs/models/all.md) yielded 110 **entries**, not 110 distinct supported model IDs. The adjacent inventory distinguishes per-model generation research from indexed-only entries, including deprecated and non-API lines. No wire or availability is inferred from catalog membership.

## What changed

The first candidate covered Astra 6.3 generation and Luna Decisions (two models, three contracts). The expanded proposal covers four models and nine contracts: unary and streaming Chat Completions and Responses for GPT-6.3 Astra, GPT-6 Luna, GPT-6.2 Sol and GPT-6.2 Astra, plus unary Luna Decisions. Its two new model cards join nine existing official sources. Model card sections “Model details”, “Endpoints” and “Supported features” are evaluated together with each method's “Body Parameters”. Structural replay is not proof that an endpoint will accept a given account or payload.

| Model | Chat functions | Responses functions | Reasoning constraints |
| --- | --- | --- | --- |
| [GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra.md) | No | Yes | Fixed low, medium, high, xhigh or max. Omit effort for persistent reasoning. |
| [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna.md) | Only with reasoning_effort=none | Yes | none, low, medium (default), high, xhigh or max. |
| [GPT-6.2 Sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol.md) | No | Yes | Explicit none is rejected. |
| [GPT-6.2 Astra](https://developers.openai.com/api/docs/models/gpt-6.2-astra.md) | No | Yes | Explicit none is rejected. |

The [deployment checklist](https://developers.openai.com/api/docs/guides/deployment-checklist.md), “Choose a model for the workload”, resolves otherwise ambiguous generic feature labels. Conditional Luna calling is not reduced to a boolean. Tool argument/parallel behavior on explicitly non-calling Chat contracts is not applicable, rather than evidence of support. The [function-calling guide](https://developers.openai.com/api/docs/guides/function-calling.md), “Parallel function calling”, separates parallel functions from built-ins. The Responses parameter defaults to true but is a permission on supported configurations, not proof of unconditional per-model support or actual concurrent execution.

## Facts that need more than a route

- All four model cards document 1,050,000 context, 922,000 maximum input and 128,000 maximum output. The first and last are represented independently. The input ceiling is not a derived limit and is not represented by either number. Audio input on Astra 6.3 is scoped to Responses; a video tool does not prove video input. No negative modality is inferred from mere absence.
- The model cards identify structured outputs. [Responses](https://developers.openai.com/api/reference/resources/responses/methods/create.md) uses text.format; [Chat](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create.md) uses response_format. Both document JSON Schema mode. A strict subset of schemas is not arbitrary JSON Schema conformance; JSON object mode is a distinct contract. The schema-mode assertion does not establish either of those separate claims.
- The checklist's “Use reasoning.encrypted_content” section distinguishes previous_response_id for stored responses from preserving unmodified encrypted reasoning items for stateless continuation. The Responses method disallows combining previous_response_id and conversation. Reasoning context may be all_turns, current_turn or automatic; a single mandatory replay policy or a single text field loses those distinctions.
- Chat usage is conditional: stream_options.include_usage requests an additional aggregate chunk before the sentinel. Its choices are empty; interruption can prevent receipt. A universal final-only guarantee would be incorrect. This does not specify Responses usage.
- [Decisions](https://developers.openai.com/api/reference/resources/decisions/methods/create.md), “Body Parameters”, “Returns” and “Response example”, establishes a unary JSON request/response for Luna. It takes 1–400 ordered predicate, choice or score questions; choice requires 2–255 unique choices. Refusal is also an answer variant. Image inputs accept data or HTTP(S) URLs, not file IDs; each tool output requires a matching call ID. These semantics are distinct from generation, and unary support does not claim other modes are impossible.

## Remaining investigation

Batch is advertised in the model cards, not verified as equivalent to synchronous inference. Files, realtime, embeddings, image, audio and moderation require their own operation-specific inventories, not reuse of these generation claims. Prompt-caching feature labels do not establish TTL or breakpoint compatibility per model. Lifecycle and regional/access differences require direct evidence, not the “Latest” badge. No observations were created and no API credentials were used. Any additional coverage or schema changes must be re-integrated and reviewed against the resulting candidate identity.

[Documented catalog inventory](openai-catalog-inventory.json).

## Verified registry delta

| Metric | Previous audited candidate | This candidate |
| --- | ---: | ---: |
| Contracts | 3 | 9 |
| Models | 2 | 4 |
| Surfaces | 3 | 3 |
| Operation descriptions | 3 | 9 |
| Explicit wire/generation values: established | 26 | 106 |
| Explicit wire/generation values: unknown | 12 | 64 |
| Explicit wire/generation values: disputed | 0 | 0 |

Counts include only explicit wire/generation Knowledge values; missing fields and out-of-scope models are not represented by the count. No completeness or provider behavior is inferred from it.

Models: `openai/gpt-6-luna`, `openai/gpt-6.2-astra`, `openai/gpt-6.2-sol`, `openai/gpt-6.3-astra`.

Surfaces: `openai/chat-completions`, `openai/decisions`, `openai/responses`.
