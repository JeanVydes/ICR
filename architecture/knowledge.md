# Knowledge

How the Registry represents what it knows.

## Claim and Knowledge

Implemented in `crates/icr/src/knowledge/claim.rs`.

```
pub enum Knowledge<T> {
    Unknown,
    Established(Claim<T>),
    Disputed(DisputedClaim<T>),
}
```

- `Unknown` means no established value. It is not "unsupported", "absent" or
  zero.
- `Established` carries a value and its non-empty `EvidenceRefs`.
- `Disputed` holds at least two distinct incompatible alternatives. Equal values
  consolidate their evidence; alternatives are ordered so the result does not
  depend on submission order.

Constructors and deserialization enforce the same invariants. The wire form is
tagged by `state`:

```json
{
  "state": "established",
  "value": 131072,
  "evidence": [
    {
      "kind": "source",
      "revision": "example/context-limits-r1",
      "locator": { "kind": "section", "heading": "Context limits" }
    }
  ]
}
```

Two values with different applicable scopes are not automatically
contradictory: scope is part of the claim's applicability, not of the dispute.

## Support is not knowledge

Do not duplicate Norte's `ParameterSupport`. A property that is intrinsically
binary uses `Knowledge<bool>`: `Unknown`, `Established(true)`,
`Established(false)` or `Disputed`. Do not nest an unknown support value inside
an unknown knowledge wrapper.

## Evidence

One authoritative reference type, `EvidenceRef`, and one authoritative
collection, `EvidenceRefs`, live in `crates/icr/src/evidence/reference.rs`.
A source URL alone is never sufficient: a reference names a captured
`SourceRevisionId` and a `SourceLocator` (section, JSON pointer or repository
file range), or an `ObservationId` and the assertion it evaluated.

## Applicability

Conditions are explicit rather than arbitrary flags:

```
pub struct Applicability {
    region: Option<RegionId>,
    access_tier: Option<AccessTierId>,
    deployment: Option<DeploymentId>,
    execution: Option<norte_types::ExecutionMode>,
    validity: ValidityInterval,
}
```

`None` means the condition is unrestricted by that field, not that the value was
verified universally. An assertion's scope must not exceed its evidence's scope.
Observed time, retrieval time and claimed effective time remain separate.
