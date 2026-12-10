# 0008: Main only

## Decision

`main` is the sole permanent integration line.

## Reason

Long-lived `dev`, `staging` or `maintenance` branches accumulate divergence and
let published knowledge differ from the reviewed line. Temporary branches for
coherent objectives are enough.

## Consequences

- Work happens on short-lived branches that merge into `main`.
- Published revisions are identified by commits and release manifests.
- After a merge, redundant branches are verified and retired.

## Invariants

No force pushes or destructive resets, and no permanent branch other than
`main`.
