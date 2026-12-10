# 0004: Concurrent proposals

## Decision

Research integrates through optimistic semantic proposals, with one
publication authority.

## Reason

Several researchers may investigate the same entities concurrently. Blocking
each other wastes work; last-write-wins loses evidence and silently erases
contradictions. Preconditions make concurrent changes explicit.

## Consequences

- A proposal records its base revision and per-property expected state.
- Integration is atomic and validates the complete candidate.
- Equal values consolidate evidence; incompatible values become explicit
  disputes at the same scope; distinct valid scopes stay separate.
- Stale proposals are rejected, not force-applied.

## Invariants

Concurrent research cannot overwrite accepted knowledge, and no proposal is
partially published.
