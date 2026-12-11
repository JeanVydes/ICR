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

A proposal's base is not assumed current. The candidate carries an identity of
its own: `CandidateId` is the revision it was integrated against plus the
canonical digest of its content, so an approval cannot be reused for a
different result under the same proposal id.

Knowledge authority is not a property of the address. A JSON Pointer is only an
address; `integration::authority` classifies it against the record and decides
what may change it:

- a knowledge document accepts only the semantic operations (`Establish`,
  `Dispute`, `AttachEvidence`, `ResolveDispute`, `Supersede`, `Correct`,
  `Withdraw`);
- a path inside a knowledge document is refused outright;
- a `Claim<T>` is knowledge even though its wire form has no `state` tag, and is
  protected the same way;
- an ancestor of knowledge accepts `Set` only when every knowledge document below
  it survives unchanged, and refuses `Remove` when it holds any;
- a location that does not exist yet is not structural authority: a payload that
  introduces a knowledge document is refused, so a generic `Set` cannot establish
  a claim.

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

Validated revisions are compared at their domain boundaries, not by walking
JSON. Each record type, each knowledge value, each scope and each evidence
relation has one typed comparison, and the output is a `ChangeSet` of
`SemanticChange` values addressed by `ChangeAddress`.

Identity, not position, decides what is compared with what. A quirk assertion is
identified by its surface, operation, applicability scope and quirk category,
with its deviation and evidence compared as attributes: two assertions sharing
one operation are distinct, an evidence-only change stays an evidence change,
and reordering equivalent assertions reports nothing.

A state comparison reports what changed between two datasets. It does not infer
why: whether a value changed by correction, supersession or administrative
repair is recorded by the accepted proposal and its integration, not
deduced from two snapshots.
