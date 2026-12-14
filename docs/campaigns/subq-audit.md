# SubQ contract audit

Scope: Savant 1.4 on Chat Completions and Responses, and Snap 1.3 on Decisions.
Do not treat `latest` or other model aliases as equivalent.

| Surface | Canonical additions and remaining scope |
| --- | --- |
| Savant 1.4 Chat | Reasoning is exposed in the named `reasoning` field. The SSE contract requires the `[DONE]` sentinel. JSON Schema is represented as **Preview**, scoped to this exact model and surface, with Chat-specific request placement. |
| Savant 1.4 Responses | The effort control uses a reasoning object. A terminal event is required; completion is not the only documented terminal outcome. JSON Schema is **Preview** here too, with the independent Responses request path. |
| Snap 1.3 Decisions | Retains the separately documented System One Decisions operation and unary mode. No Savant generation or Preview output claims are inherited. |

The [Structured Outputs guide](https://docs.subq.ai/using-the-api/structured-outputs/)
and the endpoint/field references distinguish Chat `response_format.json_schema`
from Responses `text.format`. The map does not claim exact schema keyword or
strict-mode parity. Chat vs Responses replay, reasoning payloads and usage are
conditional and not collapsed into one unconditional value; no unproved maximum
output has been added. Historical Norte SDK conformance files are exact pinned
Git sources, not new runtime observations or proof of current provider deployment
behavior. Section paths and individual claims are in the contribution documents.

## Verified registry delta

| Metric | Previous audited candidate | This candidate |
| --- | ---: | ---: |
| Contracts | 3 | 3 |
| Models | 2 | 2 |
| Surfaces | 3 | 3 |
| Operation descriptions | 3 | 3 |
| Explicit wire/generation values: established | 24 | 30 |
| Explicit wire/generation values: unknown | 12 | 8 |
| Explicit wire/generation values: disputed | 0 | 0 |

Counts include only explicit wire/generation Knowledge values; missing fields and out-of-scope models are not represented by the count. No completeness or provider behavior is inferred from it.

Models: `subq/savant-1.4`, `subq/snap-1.3`.

Surfaces: `subq/chat-completions`, `subq/responses`, `subq/systemone-decisions`.
