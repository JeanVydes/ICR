# 0002: Git authority

## Decision

Git is the authority for published knowledge.

## Reason

Knowledge needs reviewable history, attribution, reproducibility and rollback.
A database can be rebuilt; the published lineage cannot be silently rewritten.

## Consequences

- Operational storage is never authoritative for published records.
- Snapshots and reports are deterministic projections of committed revisions.
- Release manifests identify exact revisions and artifact digests.

## Invariants

A published revision is reconstructible from the recorded Git revision, and no
second editable ledger of knowledge exists.
