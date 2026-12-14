# Architecture

ICR is a typed, deterministic knowledge and contribution engine for inference
contracts. Research acquisition is external; ICR accepts structured evidence
and proposals, validates their meaning, integrates them against an explicit
base, resolves knowledge and generates reproducible snapshots.

## Invariants

1. **Knowledge, not execution.** ICR does not run investigators, probes,
   schedules, workers, webhooks or provider clients.
2. **Evidence, not assumptions.** Claims retain their supporting evidence,
   applicability, temporal scope and uncertainty.
3. **Revisions, not overwrites.** Git is authoritative for accepted knowledge;
   candidate generation is based on an explicit revision and preconditions.
4. **Concurrent research, controlled integration.** Contributors may work from
   the same base. Incompatible changes and stale bases are surfaced; no
   last-write-wins behavior is allowed.
5. **Harness independence.** Humans, scripts, CI, agents and future adapters
   use the same domain API and open JSON contracts.
6. **Deterministic processing.** Validation, integration, resolution, semantic
   diff and snapshot generation are deterministic for the same inputs.
7. **External orchestration.** Git branches, pull requests, review permissions,
   merge and scheduling belong to external collaboration systems.

## Components and dependency direction

`icr` owns domain identities and records, evidence, registry loading and
validation, resolution, proposal integration, semantic diffs, candidate
materialization, schema generation and snapshot generation and verification. It contains no
provider network client, credential handling, task persistence or runtime.

`icr-cli` is a thin composition over the library. It parses arguments and files,
calls the same domain functions as Rust consumers and emits stable structured
results. It must not carry a second implementation of validation or merging.

Public JSON Schemas define language-independent file boundaries. The Rust
library and CLI are consumers of the same domain contracts, not authorities
that external contributors must use. A Python tool or human may construct a
proposal as long as it satisfies the public schemas and semantic validation.

Dependencies point from CLI to library and from library only to the minimum
shared inference vocabulary needed for type correctness. Registry snapshots
remain consumable without Rust, Norte, or any contributor harness.

## Knowledge and evidence

The registry describes providers, models, offerings, surfaces, wires,
operations and scoped claims. Unknown is distinct from unsupported, false,
absent or zero. Evidence identifies what a source or experiment supports;
observations record what was seen, with provenance and limitations. A valid
digest proves integrity of bytes, not authenticity or sufficiency of evidence.

Experiments are records, not executable jobs. `ProbeSpec` describes a
bounded request and assertions. `Observation` records a response;
`ObservationEvaluation` compares it to the spec without sending a request. ICR
does not load credentials or infer current remote behavior from a fixture.

Evidence categories must distinguish documentation, raw protocol behavior,
specific SDK behavior, semantic behavior, transport behavior and fixtures. HTTP
success alone is not proof of a capability. Fixture success is not proof of
current provider behavior. Authenticity and sufficiency are review questions.
See [architecture/evidence.md](architecture/evidence.md).

## Proposals and integration

The sole knowledge mutation path is:

```text
base registry revision + evidence/observations + proposal
                             |
                             v
                validated candidate + semantic diff
                             |
                             v
             explicit materialization into a Git change
                             |
                             v
                     external review and merge
```

A proposal declares its base revision, target identities, preconditions and
explicit mutations. Integration verifies the base and preconditions, validates
references and evidence, applies domain-aware partial changes, then returns an
inspectable candidate. Omitted fields preserve prior knowledge. Deletions are
explicit mutations. Collection identity derives from domain types rather than
array position or arbitrary JSON property names. Duplicate identities are
rejected where the domain requires uniqueness. Conflicts are represented or
reported; they are never silently overwritten.

Two proposals against the same base may integrate independently. If one is
accepted first, the other must be rebased or reformulated against the new Git
revision and revalidated. Preconditions prevent stale proposals from being
accepted as if they applied to current knowledge. Git and PR review provide
collaboration and authorization; ICR does not need distributed locks.

See [architecture/contributions.md](architecture/contributions.md) and
[architecture/decisions/0016-harness-independent-engine.md](architecture/decisions/0016-harness-independent-engine.md).

## Resolution and publication

Resolution is a pure operation over a validated registry and a request
containing offering, surface, operation, applicability and time. It returns the
effective supported knowledge with uncertainty and conflict information intact.

Candidate export is a private/local representation containing the proposal and
its resulting identity; verification replays the proposal against the base
rather than duplicating the full Registry. The CLI checks that the Registry
file set and contents on disk match that Git base. A snapshot is generated from validated Registry content and may record its Git
revision. `icr export` writes files into a new directory; `icr verify` checks
those files. Snapshot generation is deterministic and verification establishes
integrity, not authenticity. ICR does not coordinate distribution, concurrent
readers or writers, retention, recovery or machine-crash durability.

## Authority and integrations

Git history is authoritative for canonical data. Schemas are generated from
normative domain types. Candidate directories and distribution snapshots are
derived artifacts. Review reports can attest which candidate was inspected but
do not grant merge or approval authority. External Git hosting determines
who may approve and merge.

Future Norte Code plugins, MCP servers, language SDKs and automation may wrap
the public library, CLI or JSON contracts. They must not introduce new domain
rules or privileged contributor identities. No such integration is part of
this repository's runtime.

## Security boundary

All external JSON, evidence, proposals and artifacts are untrusted. Apply size
and path limits, reject malformed or duplicate-key JSON where required, validate
all references, and write outputs atomically. See [SECURITY.md](SECURITY.md)
and [architecture/security.md](architecture/security.md).
