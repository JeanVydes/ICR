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
