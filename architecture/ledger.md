# Ledger

The authoritative history of published knowledge, and how concurrent work is
integrated.

## Authority

Git's protected `main` lineage is authoritative. The ledger is revision-oriented:
research runs and observations are not published revisions, and a daily report
is a derived time-window query, not a maintained event file.

## Published revision

Each published revision is immutable. Its generated manifest records the schema
version, the exact Registry revision, the dataset digest and the artifact
digests. Operational wall-clock timestamps stay outside the canonical digest
unless they are actual domain data. Given the same revision and generator
version, the snapshot is byte-identical.

## Proposals

```
pub struct Proposal {
    id: ProposalId,
    base: RevisionId,
    origin: ProposalOrigin,
    changes: Vec<ProposedChange>,
}
```

Each `ProposedChange` names a `PropertyRef` (entity plus canonical pointer), an
`ExpectedState` (`Absent` or `Present { digest }`) and a `Mutation` (`Set`,
`Remove`, `AttachEvidence`). Proposals cannot carry executable code, and a
mutation is parsed into the target's typed representation: an arbitrary JSON
patch cannot bypass constructors, evidence validation or structural invariants,
and cannot change an entity's identity.

## Integration

Application is atomic: if one dependent mutation in a proposal is invalid,
none of it is published. The integrator:

- verifies identity of the proposal for idempotency;
- checks the base revision exists;
- verifies property-level preconditions against the researcher's base;
- consolidates equal values' evidence;
- keeps compatible distinct scopes as separate claims;
- preserves valid conflicting claims as explicit conflicts;
- rejects stale proposals;
- validates the complete candidate before returning it.

A proposal's base is not assumed current.

## Single logical publisher

The candidate is built against a specific parent revision. The publisher checks
that the publication base still matches the protected branch, and rebuilds or
revalidates if another integration moved it. No force pushes, no publishing a
stale candidate. Protected-branch up-to-date checks or a merge queue provide
the atomicity; the project does not invent a distributed Git consensus service.
Automatic merging remains disabled until that guarantee is implemented and
verified.

## Canonicalization

One canonicalization implementation serves content digests, preconditions,
dataset digests and deterministic snapshots. `serde_json::Value::to_string()` is
not assumed to be an interoperable canonical JSON standard, and
`Digest::of_json` is not by itself evidence of one. Duplicate keys are rejected
before canonicalization; exact monetary amounts use an explicit decimal
representation.

## Semantic diff

Validated revisions are compared to produce a `ChangeSet` with categories such
as `EntityAdded`, `EntityChanged`, `EntityRemoved`, `ClaimEstablished`,
`ClaimChanged`, `ClaimDisputed`, `DisputeResolved`, `EvidenceAttached` and
`LifecycleChanged`. The diff distinguishes a changed value from added supporting
evidence, and removing a record from the current snapshot does not erase its
historical existence.
