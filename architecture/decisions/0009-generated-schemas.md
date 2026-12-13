# 0009: Generated schemas

## Decision

Generated JSON Schema is the public structured-data contract, produced by
Schemars from the canonical Rust types in one schema module.

## Reason

A handwritten schema drifts from the type it describes. Generating it from the
representation makes drift a compile-and-CI failure instead of a silent
contract defect.

## Consequences

- The dialect is spelled explicitly (Draft 2020-12) rather than inherited from a
  library default.
- CI regenerates and compares committed artifacts.
- Shared Norte types that cross the JSON boundary use the schema support at the
  pinned SDK revision; ICR does not define substitute schema types or
  serialization annotations for them.
- Schema generation and schema validation remain separate responsibilities.

## Invariants

No committed schema is maintained by hand.
