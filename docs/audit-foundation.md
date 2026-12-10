# Foundation audit

An independent inspection of the source at checkpoint `5b0eecc`, against the
invariants the architecture requires. Each row states whether the invariant was
already enforced and by what.

| Invariant | Status at `5b0eecc` | Enforcement |
| --- | --- | --- |
| Identifier validation and serialization agree with generated schemas | Enforced | `identity.rs` shares one grammar; `tests/identity.rs` compares the published pattern with the constructor over a generated corpus |
| Disputed claims require genuinely distinct alternatives | Enforced | `DisputedClaim::new` consolidates equal values and rejects fewer than two; `Knowledge`'s deserializer goes through it |
| Evidence consolidation is deterministic | Enforced | Consolidation then sorting by value; `tests/knowledge.rs` checks order independence |
| Invalid evidence references cannot enter a validated Registry | **Gap, now fixed** | The validator only checked provider documentation. Every `Knowledge` value in every record is now checked against the evidence index, including disputes and observation assertions |
| Unknown knowledge is not silently converted into a negative assertion | Enforced | `Knowledge::Unknown` is its own state; there is no `false` default |
| Offering bindings preserve provider and surface consistency | Enforced | `validate_offering` checks the surface's provider, and duplicate bindings are rejected |
| Registry loading rejects duplicate identities | Enforced | `collect` fails when two records share a key |
| Duplicate JSON keys are rejected at the parsing boundary | **Gap, now fixed** | `parse_unique` walks every record before typed parsing and reports `RegistryError::DuplicateKey` |
| Dataset loading is bounded | Enforced | `MAX_RECORD_BYTES` per record; `tests/dataset.rs` covers an oversized file |
| Record identity and filesystem placement cannot introduce traversal or ambiguity | Enforced | Identifiers reject `..` and empty segments; records are keyed by their identity field, which must equal the file's declared identity, so placement cannot override it |
| Generated schemas are not independent authorities | Enforced | `schema/artifacts.rs` derives them from the canonical types; a test fails on drift |
| No temporary implementation has become a permanent Norte type | Enforced with a documented adaptation | The four `schemars` annotations are valueless description types, listed in `upstream-blockers.md` for removal |

## Corrections made after the audit

- Duplicate JSON object keys are rejected before typed parsing.
- Evidence references are validated across every knowledge-bearing record,
  not only documentation links.
- The evidence index now owns sources, and source revisions must name one.
- Observations carry their probe, scope, time, assertion outcomes and
  sanitized artifacts instead of a bare list of assertion names.
- An offering with no surface binding is rejected, since nothing could resolve it.
- `ObservationRecord` and `SourceRevision` keys must match their records.
