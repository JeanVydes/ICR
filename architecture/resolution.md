# Resolution

Turning validated knowledge into an effective descriptive contract.

## Inputs

```
pub struct ResolutionRequest {
    offering: OfferingId,
    surface: SurfaceId,
    operation: norte_types::InferenceOperation,
    conditions: ResolutionConditions,
    as_of: jiff::Timestamp,
}
```

The resolver receives an immutable validated Registry. It never reads the
system clock (the caller supplies `as_of`) and never fetches data.

## Algorithm

1. Resolve the offering.
2. Resolve the requested offering binding.
3. Resolve its provider and API surface.
4. Resolve its wire contract.
5. Select the requested operation.
6. Collect claims applicable to the requested conditions.
7. Apply only explicitly defined semantic refinements and compatible deviations.
8. Consolidate equal values and their evidence.
9. Preserve incompatible values as disputed.
10. Produce a resolved contract and its provenance.

No generic JSON deep merge, no provider inheritance graph, no first-match-wins
for incompatible claims, and no silent fallback from a missing property to
another offering's known property.

## Outcomes

```
pub enum ResolutionOutcome {
    Resolved(ResolvedContract),
    Ambiguous(AmbiguousBinding),
    NotApplicable(NotApplicableReason),
}
```

Invalid input and operational failure are typed errors. Unknown properties in a
valid contract do not necessarily fail resolution.

## SDK projection

Building an executable Norte profile is a separate operation:

```
ResolvedContract + authorized credentials + available Norte adapter
    → executable profile
```

It rejects unresolved requirements needed for safe execution: unknown
authentication, a disputed base URL, an unsupported wire adapter, incompatible
quirks, or missing required routes. It never converts unknown capabilities into
confirmed unsupported ones to satisfy a constructor.

The `VendorProfile` that Norte constructs is execution configuration, not a
Registry entity, and is never stored as the authoritative provider record.
