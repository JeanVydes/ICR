# Registry knowledge and Norte consumption audit

Reference sources for this comparison are Norte SDK 0.1.0 (release source
`5303862eed36aa4bc142e9e96d5c0244d1ddc1fb`) and the ICR SDK pin
`e3aec08696a426192c719a1b289648a715734a3a`. The relevant SDK feature, reasoning,
operation, continuity and quirk definitions are present in the pin. This change
does not move the dependency or make registry declarations executable.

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
