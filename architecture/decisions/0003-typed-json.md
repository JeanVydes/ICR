# 0003: Typed JSON

## Decision

Canonical knowledge is typed JSON, with bounded, schema-defined open extensions
only at genuinely open boundaries.

## Reason

JSON is the interoperable distribution format. Typed Rust representations with
Serde and Schemars keep the published contract and the internal model the same,
while open vendor payloads still need a place to live.

## Consequences

- Schemas are generated from the canonical types, never handwritten in parallel.
- `serde_json::Value` is not the internal domain model.
- Each dynamic payload has a named owner, validation semantics and bounds.
- Extension documents are schema-validated locally; remote references are
  forbidden by default and extensions cannot override standard properties.

## Invariants

Every record crossing the JSON boundary deserializes through its validated
constructors.
