# 0011: Unified contributions

> **Partially superseded by [0016](0016-harness-independent-engine.md).** The
> single proposal/candidate path remains; any internal researcher or automatic
> GitHub lifecycle described below is historical.

## Decision

Every authoritative knowledge change enters `main` through a pull request,
regardless of origin.

## Reason

A privileged path for first-party automation would exempt the least supervised
changes from the most reviewable process, and split review into two systems with
different standards.

## Consequences

- Human edits and agent proposals converge on the same candidate dataset.
- `Proposal` remains an internal primitive for concurrency, not a second
  publication mechanism.
- Contribution policy (`ReportOnly`, `ProposalOnly`, `DraftPullRequest`,
  `ReviewPullRequest`) has no direct-publication variant.

## Invariants

Research origin affects attribution, never the evidence or verification
standard.
