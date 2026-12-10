# 0009: Generated schemas

## Decision

Generated JSON Schema is the public structured-data contract, produced by
Schemars from the canonical Rust types in one schema module.

## Reason

A handwritten schema drifts from the type it describes. Generating it from the
representation makes drift a compile-and-CI failure instead of a silent
publication defect.

## Consequences

- The dialect is spelled explicitly (Draft 2020-12) rather than inherited from a
  library default.
- CI regenerates and compares committed artifacts.
- Where a shared Norte type lacks `JsonSchema`, a narrow annotation describes
  the existing serializer with round-trip tests, rather than duplicating it.
- Schema generation and schema validation remain separate responsibilities.

## Invariants

No committed schema is maintained by hand.
