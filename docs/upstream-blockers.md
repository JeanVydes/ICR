# Norte upstream requirements: resolved

The ICR dependency now uses Norte revision
`71e2abba61e7b8292f7e4f7255c76adfb86d272a`. The schema and vocabulary blockers
listed in the previous handoff are resolved in that revision.

| Requirement | Upstream support at the pinned revision | ICR status |
| --- | --- | --- |
| `ProviderId`, `ModelId`, and `WireFamily` JSON Schema | Canonical Norte types implement `schemars::JsonSchema` behind the `schema` feature. | ICR derives schemas directly from the Norte fields. |
| `Digest` JSON Schema | Canonical Norte `Digest` describes its serialized lowercase SHA-256 representation. | ICR uses Norte `Digest` directly. |
| `ParameterSupport` serialization and schema | Norte defines `Supported`, `Unsupported`, and `Unknown` with Serde and `JsonSchema`. | ICR can retain the distinction; an omitted or unknown declaration is never treated as unsupported. |
| `GenerationSupport` schema | Norte derives `JsonSchema` for its supported set and completeness flag. | No downstream copy is needed. |
| Credential-free authentication description | `norte_types::AuthRequirement` describes no-auth, bearer, named header/query, and AWS signing requirements without a credential. | Keep secret-bearing `norte_http::AuthScheme` out of Registry records; use `AuthRequirement` where descriptive auth is modeled. |

ICR removed its temporary schema annotation types, their `schemars(with = ...)`
references, and the round-trip tests that existed only for those shims. Schema
generation now follows the canonical Norte types at the pinned revision.

One separate digest caveat remains: `Digest::of_json` hashes the serialized
JSON bytes and does not itself promise an interoperable canonicalization
standard. Cross-language digest comparison still requires an explicitly chosen
canonical JSON format.
