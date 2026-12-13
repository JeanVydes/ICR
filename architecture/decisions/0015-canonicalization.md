# 0015: Canonicalization format

## Decision

Registry digests hash `icr-canonical-1`: a fully specified restricted JSON
representation (sorted object keys, preserved array order, raw UTF-8 strings with
minimal escaping, `i64` integers only, 128-level depth bound).

## Reason

Digests are preconditions for proposals and identities for snapshots, so they
must not depend on a serializer's incidental output. `serde_json::Value::to_string`
preserves insertion order and prints floats, and RFC 8785 numbers follow
ECMAScript rules; neither matches the Registry's needs. A restricted
representation is small enough to specify completely and verify independently.

## Consequences

- Floats and out-of-range integers are rejected rather than rounded.
- Non-ASCII text is not escaped, so one string has one spelling.
- Set-like collections must be ordered before storage.
- An independent Python verifier checks the golden fixtures.
- Changing any rule requires a new format version.

## Invariants

The same value always produces the same bytes, and different domains never
compare their digests to each other.
