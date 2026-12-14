# Ledger and Git authority

The Registry is the canonical knowledge dataset. Git records accepted changes;
ICR integrates a proposal into an isolated candidate and verifies that the
candidate matches its declared Git base.

## Authority

The accepted Git commit history on `main` is authoritative. A revision is a Git
object name, and Registry bytes are read and checked against that commit's
blobs. ICR keeps no second editable ledger of published revisions. In-memory
proposal admission exists only to detect exact replay or conflicting reuse
within an integration session.

## Published snapshots

A snapshot is deterministically generated from a validated Registry at a
specific Git revision. Its manifest records the schema version, revision,
canonical dataset digest, and artifact digests. Operational timestamps are
excluded unless they are domain data. A generated snapshot is verifiable; its
manifest does not establish publisher identity or replace Git authority.

## Proposals

A proposal declares its schema version, identity, base `RevisionId`, origin,
author-recorded creation time and typed changes. Each change names a
`PropertyRef`, an `ExpectedState` (`Absent` or `Present { digest }`) and a typed
`Mutation`. Proposals cannot carry executable code, and arbitrary JSON patches
cannot bypass constructors, evidence validation or structural invariants.

Integration requires the declared base to equal the current Git revision
provided by the caller. It does not maintain a set of historical revisions or
claim to prove that an arbitrary Git object exists. The caller verifies the base
through Git before loading the Registry; the CLI checks the declared revision
against the actual tracked blobs and complete canonical file set.

## Integration

Application is atomic: if one dependent mutation is invalid, no candidate is
returned. The in-memory admission guard detects proposal identity replay. The
integrator then checks property preconditions against the supplied Registry,
consolidates evidence for equal values, preserves compatible scopes and
conflicting claims, rejects stale preconditions, and validates the complete
candidate.

A candidate identity combines its Git base revision with its canonical content
digest. Knowledge authority is determined by `integration::authority`, which
classifies typed Registry locations and permits only semantic operations on
knowledge. Generic structural changes cannot bypass that boundary.

## Git operations

ICR does not merge branches or maintain logical publisher state. Git hosting
provides review, permissions and merge. A candidate is attributable only when
its Registry matches its declared base commit; after merge, the resulting Git
commit is the accepted revision. Snapshot generation follows that accepted
content.

## Canonicalization

One canonicalization implementation serves content digests, preconditions,
dataset digests and deterministic snapshots. Duplicate keys are rejected
before canonicalization. A digest is not assumed to be interoperable unless the
canonical JSON format is explicit.

## Semantic diff

Validated revisions are compared at their domain boundaries. Identity, not
position, determines what is compared. A quirk assertion is identified by its
surface, operation, applicability scope and quirk category; evidence-only
changes remain evidence changes, and reordering equivalent assertions changes
nothing.

A state comparison reports what changed, not why. Whether a value changed by
correction, supersession or administrative repair is recorded by the accepted
proposal and review, not inferred from two snapshots.
