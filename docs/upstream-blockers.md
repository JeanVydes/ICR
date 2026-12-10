# Upstream blockers

Requirements on Norte that ICR cannot satisfy locally without duplicating its
types. Each entry records the exact owner, the current behavior at the pinned
revision, what is required, and what it affects.

Pinned revision: `a9116c7f624d9888302573c1f7ad265ae3225ba6`.

Do not modify Norte independently while its SDK maturity initiative is active.
Do not introduce local substitutes; a narrow schema annotation at the Registry
boundary is the only accepted temporary adaptation, and it is removed as soon
as the upstream implementation exists.

## 1. `JsonSchema` for `ProviderId`

- **Owner**: `norte-core`, `src/id/mod.rs` (`name_id!(ProviderId, ...)`).
- **Current behavior**: `Serialize`/`Deserialize` as a plain JSON string,
  validated by `ProviderId::new`: non-empty, at most 128 bytes, lowercase
  letters, digits, `-`, `_` or `/`.
- **Required**: `schemars::JsonSchema` describing that same string.
- **Compatibility**: additive trait implementation; no wire change.
- **Tests**: round-trip a valid id and reject an invalid one against the
  generated schema.
- **ICR impact**: `Provider.id`, `Offering.provider`, `ApiSurface.provider`,
  `VerificationScope.provider`, and the `ProviderIndex` key. Currently annotated
  through `schema::ProviderIdJson`.

## 2. `JsonSchema` for `ModelId`

- **Owner**: `norte-core`, `src/id/mod.rs`.
- **Current behavior**: JSON string, at most 128 bytes, ASCII alphanumerics and
  `-`, `_`, `.`, `/`, `:`, `@`.
- **Required**: `schemars::JsonSchema`.
- **Compatibility**: additive.
- **Tests**: `models/gemini-2.5-pro`, `claude:3@beta` and an invalid id.
- **ICR impact**: `OfferingBinding.model_id`, `VerificationScope.model_id`.
  Currently annotated through `schema::ModelIdJson`.

## 3. `JsonSchema` for `WireFamily`

- **Owner**: `norte-core`, `src/id/mod.rs`.
- **Current behavior**: JSON string, at most 128 bytes, ASCII alphanumerics and
  `-`, `_`, `.` (no `/`).
- **Required**: `schemars::JsonSchema`.
- **Compatibility**: additive.
- **Tests**: `openai-chat`, `gemini.generate`, and rejection of `openai/chat`.
- **ICR impact**: `ApiSurface.wire`. Currently annotated through
  `schema::WireFamilyJson`.

## 4. `JsonSchema` for `Digest`

- **Owner**: `norte-core`, `src/id/mod.rs` (`content_hash!(Digest)`).
- **Current behavior**: JSON string of 64 lowercase hex characters.
- **Required**: `schemars::JsonSchema`.
- **Compatibility**: additive. Note that `Digest::of_json` hashes serialized
  JSON text and is not evidence of an interoperable canonicalization standard;
  that is a separate concern from the schema.
- **Tests**: `Digest::of(b"...")` matches the pattern; 63 characters and
  uppercase hex are rejected.
- **ICR impact**: `SourceRevision.digest`, and later proposal preconditions.
  Currently annotated through `schema::DigestJson`.

## 5. `ParameterSupport`: Serde and `JsonSchema`

- **Owner**: `norte-types`, `src/generation_support.rs`.
- **Current behavior**: a plain enum (`Supported`, `Unsupported`, `Unknown`)
  with no derives at all.
- **Required**: `Serialize`, `Deserialize` and `JsonSchema`.
- **Compatibility**: additive derives. The wire spelling must be agreed
  (`snake_case` is the Norte convention).
- **Tests**: all three variants round-trip, and `Unknown` never deserializes as
  `Unsupported`.
- **ICR impact**: parameter-support knowledge cannot enter a schema-derived
  Registry record yet. ICR keeps the property out of its records rather than
  collapsing `Unknown` into `Unsupported`.

## 6. `JsonSchema` for `GenerationSupport`

- **Owner**: `norte-types`, `src/generation_support.rs`.
- **Current behavior**: `Serialize`/`Deserialize` as
  `{ "supported": [...], "complete": bool }`, no `JsonSchema`.
- **Required**: `schemars::JsonSchema`.
- **Compatibility**: additive.
- **Tests**: a partial list (`complete: false`) and a complete list serialize
  and validate against the generated schema.
- **ICR impact**: generation-parameter support records.

## 7. Credential-free descriptive authentication

- **Owner**: `norte-http` (`src/auth.rs`) together with the neutral semantics
  in `norte-types`.
- **Current behavior**: `AuthScheme` carries actual credentials (bearer,
  header, query, AWS signing), so it can never be serialized into the Registry.
- **Required**: a general-purpose descriptive representation of an
  authentication *requirement* (scheme name, header or query placement,
  signing algorithm) that holds no secret, distinct from `AuthScheme`.
- **Compatibility**: additive new type; `AuthScheme` is unchanged.
- **Tests**: the descriptive type contains no credential field, and the
  Registry rejects any record that deserializes into `AuthScheme`.
- **ICR impact**: authentication requirements remain evidence-only, and the
  corresponding descriptive fields stay unknown until this exists. ICR does not
  introduce a second permanent authentication vocabulary.

## Temporarily applied boundary adaptations

| Annotation | Location | Remove when |
| --- | --- | --- |
| `ProviderIdJson` | `crates/icr/src/schema/norte.rs` | Requirement 1 lands |
| `ModelIdJson` | same | Requirement 2 lands |
| `WireFamilyJson` | same | Requirement 3 lands |
| `DigestJson` | same | Requirement 4 lands |

Each annotation is tested against real Norte values in
`crates/icr/tests/upstream_annotations.rs`.
