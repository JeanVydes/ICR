# Upstream reuse

What the Registry takes from Norte, what it must not duplicate, and what is
blocked upstream.

## Pinned revision

The Norte dependency is pinned to one revision, used by every Norte package:

```
rev = "a9116c7f624d9888302573c1f7ad265ae3225ba6"
```

No mixture of crates.io versions, branches or local copies is permitted.

## Reused vocabulary

From `norte-types`: `Endpoint`, `Endpoints`, `ExecutionMode`,
`InferenceOperation`, `JobAction`, `JobPhase`, `Modality`, `OperationTransport`,
`Quirk`, `Quirks`, `SupportedParam`, `GenerationSupport`, `ParameterSupport`,
and the quirk payload types.

From `norte-core`: `ProviderId`, `ModelId`, `ModelRef`, `WireFamily`, `Digest`,
`Capabilities`, `Feature`, `ModalityCapabilities`, `ModalityLimits`,
`StreamingGranularity`, `StructuredOutputMode`, `ToolKind`, `CacheMode`,
`ContinuityScope`, `ContinuitySemantics`, `ReasoningEffort`, and
`model_catalog::{ModelInfo, ModelPage}`.

These types already provide serialization, and in several cases JSON Schema.
The Registry does not recreate them.

## Credentials

`norte_http::AuthScheme` carries actual credentials. It is never serialized into
the Registry. The Registry describes authentication requirements as evidence;
execution authentication belongs to the host. A credential-free descriptive
authentication type would be a useful upstream addition if it remains a
general-purpose inference concept.

## Known upstream gaps

These are real limitations of the pinned revision, recorded rather than worked
around with duplicate types.

| Gap | Consequence | Resolution |
| --- | --- | --- |
| `ProviderId`, `ModelId`, `WireFamily`, `Digest` have Serde but no `JsonSchema` | Registry records deriving `JsonSchema` cannot include them directly | Narrow `#[schemars(with = ...)]` annotations in `crates/icr/src/schema/norte.rs` describe the existing serializers exactly, with round-trip tests. Delete them when Norte implements `JsonSchema`. |
| `ParameterSupport` has neither Serde nor `JsonSchema` | Parameter support cannot be embedded in a schema-derived record yet | Prefer a small general-purpose upstream improvement over duplicating the enum. |
| `GenerationSupport` has Serde but no `JsonSchema` | Same | Same. |
| `Digest::of_json` hashes serialized JSON text | Not evidence of an external canonicalization standard | Choose and document a canonical JSON specification before cross-language digest verification. |

## Rules

- Reuse when the semantics match; do not force reuse when two identically named
  types mean different things.
- Do not copy Norte implementation into ICR, fork it privately, or create a
  permanent downstream substitute.
- Record a raw deviation as an observation; never claim Norte supports it by
  misusing `Quirk::Host`, whose semantics are host-defined and ignored by
  adapters.
- Modify Norte only through its own workstream, then consume the merged,
  pinned revision.
