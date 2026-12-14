# Registry knowledge and Norte consumption audit

Reference sources for this comparison are Norte SDK 0.1.0 (release source
`5303862eed36aa4bc142e9e96d5c0244d1ddc1fb`) and the ICR SDK pin
`e3aec08696a426192c719a1b289648a715734a3a`. The relevant SDK feature, reasoning,
operation, continuity and quirk definitions are present in the pin. This change
does not move the dependency or make registry declarations executable.

## Baseline before operation facts

| Evidence-backed question | Already modeled or changed here | Remaining limitation |
| --- | --- | --- |
| Generation, Batch, files, counting, decisions, live, embeddings | Existing `InferenceOperation`, `OperationTransport`, `ExecutionMode` and operation schema references. Retain the selected operation description and its provenance in `resolve`. | Detailed operation-native shapes and constraints are not implied by endpoint presence. |
| Structured output | Reuse Norte's mode vocabulary for separate JSON object, JSON Schema and strict schema claims. An optional map distinguishes supported, Preview and unsupported. | A mode does not express arbitrary schema keywords, incompatibilities, gated access, parameter combinations, or request-time entitlement. |
| Tools and streaming | Existing calling, parallel, arguments, framing, termination and usage types. | Explicit feature conditions (e.g. usage option enabled, different reasoning controls or tool kind) are not unconditional claims. |
| Reasoning, signatures, opaque blocks, continuation | Existing reasoning format, replay trigger and control, typed SDK continuation and quirks. | Replay details, provider-kept IDs vs client-carried state, effort combinations and signature placement require finer contract evidence. Never put response tokens or credentials into registry data. |
| Modalities, limits, caching and lifecycle | Existing per-modality knowledge, context/output counters, applicability, lifecycle and typed SDK cache vocabulary. | Don't treat conditional long-output beta as standard max output, assume input cap equals context or infer cache policy/access from merely a route. |
| Unknown, not investigated, unsupported, not applicable, conditional, contradictory | An established negative is not unknown; disputes keep competing evidence. Eligible scope is attached at the level the schema supports. | Coverage receipts separately record missing investigation, inapplicable fields and facts that the current model cannot safely represent. Do not invent values or collapse all states. |

Each provider keeps a separate coverage receipt and independent evidence review.
The verification pipeline distinguishes schema validity, Git replay, source byte
integrity, semantic support, coverage adequacy and runtime observations. The
first three checks cannot establish the last three by themselves.

## Reading operation facts

Use `icr resolve --registry registry --offering <offering> --surface <surface>
--operation <operation> --as-of <timestamp>`. Only a resolved outcome can
supply `operation_description.facts`. It comes from the selected
`wire.operations[i].facts`, not another operation on the same contract.
For example, a consumer can select a documented input ceiling without
confusing it with a shared token budget:

```sh
jq 'select(.outcome == "resolved") | (.operation_description.facts // {})
    | to_entries[] | select(.value.state == "established"
    and .value.value.kind == "input_tokens")
    | {id: .key, max: .value.value.max, evidence: .value.evidence}'
```

Keys are stable local property names matching `[a-z][a-z0-9_]{0,63}`, not a
vocabulary to guess across contracts. Match **kind and selector**, not key
spelling. A semantic diff addresses the entire fact at
`wire/operations/<operation>/facts/<id>`. Its named provenance entry is
`operation_description.facts/<id>`; a qualifying condition shares the
claim's evidence. No evidence is inherited from an adjacent fact.

An absent map or slot makes no assertion. An explicit unknown is not false.
Disputed alternatives have no winner. An established fact describes exactly
its conditions, not a capability grant or runtime entitlement. For example,
the following are individual claim **values**, not complete evidence records:

```json
[
  {"kind":"function_requirement","reasoning":{"mode":"disabled"}},
  {"kind":"segment_tokens","max":65536},
  {"kind":"decision_options","min":2,"max":255,"applies_to":["choice"],"unique":true}
]
```

The first requires explicit disabling, not omission or a budget. It does
not change a generic unknown to unqualified tool support. Segment limits
are not total limits. Decision bounds apply only to the named kinds.
A Batch ceiling requiring a beta applies only on that operation with that
selector. Prior thinking flows from the named source to the bound target
model, never implicitly in reverse. A set of documented continuation
strategies describes alternatives, not mandatory simultaneous steps.
File service limits specify a related service, not an extra inference
route. Cache eligibility cannot promise a hit; aggregate stream usage may
be absent after an interruption.

Norte supplies modalities, named effort levels, operations, execution modes
and structured output modes. A restricted required-reasoning predicate maps
to Norte's disabled request; it cannot express an arbitrary request.
Decision kind labels have no request text, scores or user choices. The typed
selectors are not a vendor dispatch table or an expression evaluator.

Existing serialized records load without a facts map. Empty maps serialize
as absent. Rust callers constructing an `OperationDescription` literal must
now supply `facts: Default::default()`. A previously released strict reader
may reject a new document with facts; there is no forward-reader guarantee.
The structural schemas do not replace Registry checks for scope, references,
selector collisions, cross-field limits and evidence.

These finite shapes do not model arbitrary request predicates, every schema
keyword, endpoint availability by account or region, exhaustive cache or
file policies, or every combination of budgets and tools. Do not infer
unsupported behavior from these gaps. Never store reasoning payloads, opaque
tokens, signatures, response identifiers or credentials as evidence of a mechanism.

## Consistency and extension boundary

Use the existing Norte property when its meaning is exact. For example, a
known context window belongs in generation limits. A separately documented
input ceiling is not that window: it is an operation fact. Use a distinct
bound contract when a model or surface changes the answer; do not attach
an unqualified fact to a shared contract and rely on prose to narrow it.

Registry validation compares established claims on the same contract and
operation. It rejects a function requirement when tool calling is known to
be unavailable, or when the required reasoning selection is explicitly
unsupported. The maximum input must fit the known context; two declarations
of that context must agree. The minimum requested output cannot exceed the
known maximum. Equality at these boundaries is valid. Unknowns and disputed
alternatives never supply effective bounds. Each alternative still has to be
well formed: a parameter cannot be incompatible with itself. Batch, segment
and unrelated operation limits are not aliases for generation output.

If a reusable distinction cannot be expressed, add a finite typed variant
with an explicit operation scope, selector identity, and units. Extend the
validator, regenerate schemas, and test both valid and invalid records plus
resolution, provenance and semantic diff. Prefer a dedicated typed field
for a stable, widely shared capability; never add request execution,
provider switches, or a free-form conditions language. These checks concern
consistency of the documented contract, not admissibility of a live request.
