# Canonicalization

`icr::canonical` defines the exact bytes hashed for every Registry digest. It is
an **ICR-specific, versioned restricted representation** (`icr-canonical-1`),
not RFC 8785 (JCS): JCS serializes numbers by ECMAScript rules, while ICR
rejects every number whose JSON text is not unique.

## The contract

| Property | Rule | Consequence |
| --- | --- | --- |
| Object keys | Sorted by UTF-8 byte order, recursively | Insertion order never changes the bytes |
| Arrays | Order preserved | Array order is meaningful; a set-like collection must be sorted *before* it is stored |
| Strings | `"` and `\` escaped, `\n \r \t \b \f` as short escapes, other C0 controls as `\u00XX`, everything else as raw UTF-8 | No `\u` escapes for non-ASCII; one spelling per string |
| Numbers | Integers within `i64` only | Floats and out-of-range integers are `CanonicalError`, never rounded |
| Negative zero | Not representable | It is a float (`-0.0`) and is rejected; the integer `0` is the only zero |
| Booleans, null | `true`, `false`, `null` | Standard |
| Duplicate keys | Rejected before canonicalization (`registry::parse_unique`) | `serde_json` would otherwise keep the last value |
| Depth | At most 128 nested containers | `CanonicalError::TooDeep` |
| Unsupported values | Floats, integers outside `i64` | Typed error, never a lossy encoding |

Exact monetary amounts are therefore never JSON numbers: they use an explicit
decimal string when they are introduced.

## Domain separation

Two digests of the same bytes mean different things in different domains. A
digest is only compared within its own domain, and each domain records what it
hashes:

| Domain | What is hashed |
| --- | --- |
| Record/property precondition | The canonical JSON of one property's value |
| Dataset digest | The canonical JSON of the validated Registry document |
| Snapshot manifest | The dataset digest (the manifest does not embed its own digest) |
| Evidence artifact | The raw captured bytes, not JSON (see `SourceRevision::digest`) |
| Git revision | Not a digest at all: `RevisionId` is a Git object name |

A value moved between domains is never assumed to compare equal: the domain is
part of the meaning, even when the hashed bytes coincide.

## Verification

- `crates/icr/tests/canonical.rs` covers ordering, escaping, Unicode, numbers,
  depth and digest computation.
- `crates/icr/tests/canonical_golden.rs` pins exact bytes and digests.
- `fixtures/canonical/` holds the golden documents, and
  `fixtures/canonical/verify.py`, an independent Python implementation of this
  contract, checks every fixture using only the standard library.

## Versioning

A change to any rule above is a new format version, never a silent change:
existing digests would stop matching. The version is part of the documented
contract and of any snapshot that records it.
