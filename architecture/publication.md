# Publication

Producing deterministic, verifiable distribution artifacts.

## Canonical source tree

Records are organized by owner, one canonical record per entity:

```
registry/
├── manifest.json      structural declaration, never its own Git SHA
├── providers/
├── models/
├── surfaces/          provider API surfaces (not endpoints/)
├── offerings/
├── wires/
├── contracts/
└── evidence/
    ├── sources/
    ├── revisions/
    └── observations/
```

Complete model or provider records are never copied into each offering.

## Manifest

The committed manifest declares structure only:

```json
{
  "schema_version": "0.1.0",
  "format": "icr"
}
```

The generated distribution manifest adds the exact committed source revision.

## Artifacts

```
dist/
├── manifest.json
├── registry.json
├── changes.json       only when a comparison revision is supplied
└── schema/
```

The first snapshot describes its own creation without inventing a previous
revision. No running server is required for distribution, and the JSON is
consumable without Rust.

## Immutable generations

A published distribution is never modified in place. Each publication writes a
complete, self-verifying distribution into its own immutable *generation*
directory and then replaces one *reference* (the output path, a symbolic link)
with a single atomic rename:

```
dist -> .dist.icr/generations/<generation>
```

A reader follows the reference and therefore observes either the complete
previous generation or the complete new one, never a partial distribution. A
failed or interrupted publication leaves the previous generation reachable: no
step removes the generation the reference names. Generations are retained up to
`RETAINED_GENERATIONS`, and the *oldest* unreferenced ones are pruned after the
reference has been replaced, so recent rollback targets survive.

Resolving the reference once is not enough for a multi-file read: a concurrent
publication could replace it between two reads. A reader therefore pins the
generation with `publication::pinned(output)`, which resolves the reference under
a **shared** lock and keeps that generation alive for the whole read. Retention
takes the **exclusive** lock of the same file before removing anything, so a
pinned generation is never pruned under its reader.

Concurrent publishers of one output are serialized by an exclusive advisory
lock, and each attempt stages under a unique identity, so they never share a
staging directory.

## Durability

An atomic rename is atomicity, not transactional durability, and the two are
never conflated:

- **Process crash** (default): the publisher is killed, the machine keeps
  running. Every write already made survives in the operating system's cache,
  so the published generation remains complete and the reference remains valid.
- **Machine crash** (`Durability::MachineCrash`): power loss or a kernel panic.
  Surviving it requires synchronizing every written file, every created
directory, the generation directory and the directory holding the reference,
  in that order, before the publication is reported successful. Without that
  synchronization, the reference may be durable while the generation's data is
  not.

Directory synchronization is not portable: on Windows a directory cannot be
opened for flushing, so the machine-crash guarantee is not claimed there.

## Publication outcome

Replacing the reference is the moment a publication becomes visible, so what
happens after it is reported as an outcome, never as a failed publication:

| Outcome | Meaning |
| --- | --- |
| `Published` | the reference was replaced and retention pruned the oldest generations |
| `PublishedWithCleanupFailure` | the reference was replaced; pruning failed and is retried by the next publication |
| `PublishedUndurable` | the reference was replaced; the requested durability was not established |

A caller that receives `PublishedUndurable` must not retry as if nothing had
been published: readers already observe the new generation, and only a
reconciliation that inspects the current generation can decide what to do.

## Verification

`verify` checks a distribution's integrity against its manifest: the manifest
format version, the schema version, the required artifacts, duplicate paths,
relative-only paths with no `..`, no control characters and no symlink escape,
every artifact digest, the Registry graph's semantic validity and the canonical
dataset digest. It does not establish authenticity: a manifest carries no
signature or publisher identity, so who produced a snapshot is a separate
guarantee, deliberately out of scope for now. Integrity is not authenticity.

Every input is bounded while it is read, not after it: `MAX_MANIFEST_BYTES` for
the manifest, `MAX_ARTIFACTS` for the listed entries, `MAX_ARTIFACT_BYTES` per
artifact and `MAX_DISTRIBUTION_BYTES` in aggregate. Each artifact is digested as
it streams, and the streamed size is checked, so a file that grew after its
metadata was read is still bounded. Only the Registry's bytes are retained,
because they are parsed again.


## Determinism

Stable ordering is mandatory. Output must not depend on filesystem enumeration
order, hash-map iteration, process ids, randomness, timezone, wall-clock time or
uncommitted changes. The same revision and generator version produce identical
bytes, verified by digest.

## Schema policy

Schemars generates the schemas for types that genuinely cross the JSON boundary,
from the canonical representation (`crates/icr/src/schema`), using the explicit
JSON Schema Draft 2020-12 dialect. The schema generator references reused Norte
representations; where the pinned revision lacks `JsonSchema`, narrowly scoped
annotations describe the existing serializer with round-trip tests.

Generation is not validation: schema generation is Schemars, parsing is Serde,
typed validation is the domain constructors, and external schema validation is a
dedicated validator. A schema can prove a `SourceRevisionId` is a valid string,
not that the revision exists; that is referential validation, performed by the
domain.

Never fetch remote `$ref` documents during ordinary validation; validate only
against registered trusted schemas.

CI regenerates the schemas and fails on any drift from the committed artifacts.
