# 0013: Execution effects

> **Superseded by [0016](0016-harness-independent-engine.md).** ICR no longer
> performs external research effects; this document is historical.

## Decision

Research external effects and contribution policy are authorized independently.

## Reason

Reading sources, spending money on live probes and submitting changes are
different risks. A report-only run can still incur inference cost; a proposal can
be produced offline. One combined "run type" would conflate them and make a
"dry run" misleadingly cheap or a draft PR misleadingly safe.

## Consequences

- `ContributionPolicy` controls knowledge submission only.
- `ProbePermission` (disabled, or authorized with target and budget) controls
  external effects.
- Offline execution prohibits network effects.
- Manual runs default to report-only with live probes disabled.

## Invariants

No run is called a dry run merely because it does not modify Git.
