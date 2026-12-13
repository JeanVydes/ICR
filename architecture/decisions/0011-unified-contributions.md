# 0011: Unified contributions

> **Partially superseded by [0016](0016-harness-independent-engine.md).** The
> shared proposal and Git review path remains current.

## Decision

Every authoritative knowledge change enters `main` through a pull request,
regardless of origin.

## Reason

A privileged path for first-party automation would exempt the least supervised
changes from the most reviewable process, and split review into two systems with
different standards.

## Consequences

- Human edits and externally prepared proposals converge on the same candidate
  dataset.
- `Proposal` is an input to deterministic integration, not a publication
  mechanism or authority separate from Git.
- Git hosting controls approval and merge.

## Invariants

Research origin affects attribution, never the evidence or verification
standard.
