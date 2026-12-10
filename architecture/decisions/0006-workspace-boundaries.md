# 0006: Workspace boundaries

## Decision

The target workspace has three packages, `icr`, `icr-maintenance` and
`icr-cli`, with an enforced dependency direction. A package is registered only
when it has a meaningful compilable responsibility.

## Reason

The knowledge core must remain usable without maintenance or CLI concerns, and
the maintenance system must not leak into published knowledge. The CLI composes
both.

## Consequences

- `icr-cli` → `icr` (+ optional `icr-maintenance`).
- `icr-maintenance` → `icr` + Norte.
- `icr` → minimal Norte semantic packages only, with no maintenance, server,
  database or HTTP client.
- Additional crates require an architectural decision.

## Invariants

The dependency graph is acyclic and checked from `cargo metadata`, not by
matching manifest text.
