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

## Operation-specific knowledge available through resolve

Read `operation_description.facts` and the corresponding per-fact provenance.
Savant supports low, high (default) and max effort, not disabled reasoning.
Tool choice accepts auto and none, not forced calls. The requested output
allowance includes reasoning; its minimum is one token on Chat and sixteen
on Responses. Neither the minimum nor the recommendation is an output maximum.
Schema placement is surface-specific and does not upgrade Preview to GA.

Chat sends the full conversation for a tool loop. Responses accepts a previous
response ID or a conversation, not both. For client-carried history, preserve
the original encrypted reasoning item before the associated assistant output;
when several precede a single assistant turn, only the last is used. This is
not evidence of cross-model compatibility or an unconditional replay mandate.

Both generation wires prioritize the request cache key over the session
header. Responses may use the conversation ID when neither is provided.
Key selection is not a guarantee of a cache hit. Preview file limits refer to
organization-scoped uploads (50 MiB per file, 10 MiB for images), not the
size of an inline request or a grant to access another organization's files.

Snap 1.3 has a 393,216-token context, 1–256 keyed questions, 2–2,500 options
per choice question and up to 16 images. Its zero output-token usage does not
mean zero generation capacity: this contract describes Decisions, not text
generation. Explicit streaming usage policies for Savant remain unknown.
