# Upstream reuse

What the Registry takes from Norte and what it must not duplicate.

## Pinned revision

The Norte dependency is pinned to one revision, used by every Norte package:

```
rev = "71e2abba61e7b8292f7e4f7255c76adfb86d272a"
```

No mixture of crates.io versions, branches or local copies is permitted.

## Reused vocabulary

From `norte-types`: `AuthRequirement`, `Endpoint`, `Endpoints`, `ExecutionMode`,
`InferenceOperation`, `JobAction`, `JobPhase`, `Modality`, `OperationTransport`,
`Quirk`, `Quirks`, `SupportedParam`, `GenerationSupport`, `ParameterSupport`,
and the quirk payload types.

From `norte-core`: `ProviderId`, `ModelId`, `ModelRef`, `WireFamily`, `Digest`,
`Capabilities`, `Feature`, `ModalityCapabilities`, `ModalityLimits`,
`StreamingGranularity`, `StructuredOutputMode`, `ToolKind`, `CacheMode`,
`ContinuityScope`, `ContinuitySemantics`, `ReasoningEffort`, and
`model_catalog::{ModelInfo, ModelPage}`.

These types provide serialization and JSON Schema when ICR enables Norte's
`schema` feature. The Registry uses those canonical definitions directly; it
does not recreate them.

## Credentials

`norte_http::AuthScheme` carries actual credentials. It is never serialized into
the Registry. `norte_types::AuthRequirement` is the credential-free descriptive
vocabulary; execution authentication belongs to the host.

## Upstream status

There are no outstanding type or schema blockers at the pinned revision. Norte
now provides `JsonSchema` for the shared IDs and digest, for
`ParameterSupport`/`GenerationSupport`, and for its credential-free
`AuthRequirement`. ICR removed the local schema annotations and their tests.

`Digest::of_json` continues to hash the serialized JSON bytes; that does not
establish a cross-language canonicalization standard. Choose and document a
canonical JSON format before comparing such digests across implementations.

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
