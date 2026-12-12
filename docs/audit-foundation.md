# Foundation audit

> Historical audit snapshot from checkpoint `5b0eecc`. Its operational
> recommendations and “now fixed” implementation references describe the old
> architecture, not the current system. The active architectural decision is
> [0016](../architecture/decisions/0016-harness-independent-engine.md).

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

## Corrective integration after the checkpoint

An independent audit of `ca1e4f1` and of the `audit/semantic-diff`
(`cada0ab`) and `audit/publication` (`38115bd`) branches found further gaps.
Each is now corrected with a discriminating regression that fails on the
previous implementation.

| Invariant | Status | Enforcement |
| --- | --- | --- |
| Generic mutations cannot change or remove knowledge through an ancestor | **Gap, now fixed** | `ancestor.rs` compares against the ancestor value (not the record), refuses `Remove` over knowledge, and treats a missing original path as unpreserved; `tests/mutation_authority_regression.rs` |
| Creating a location cannot establish knowledge without a semantic operation | **Gap, now fixed** | `SemanticTarget::Absent` plus `authorize_creation` in `apply.rs`; a knowledge-bearing payload is refused |
| Every knowledge-bearing domain property is protected, not only `Knowledge<T>`'s tagged shape | **Gap, now fixed** | `is_claim_document` recognizes `Claim<T>`; `tests/mutation_authority_regression.rs` |
| A change's disposition describes the actual semantic transition | **Gap, now fixed** | `apply.rs` classifies by the resulting document: establishment, evidence consolidation, conflict, resolution, supersession, correction, withdrawal |
| An offering's binding and its contract describe the same surface, and a contract speaks its surface's wire | **Gap, now fixed** | `validate_offering`, `validate_contract`; `tests/graph_invariants.rs` |
| Observation assertion identities are unique, observation targets exist, and only a passed assertion is positive evidence | **Gap, now fixed** | `validate_evidence.rs`; `tests/graph_invariants.rs` |
| Array-index shifting is detected across descendants, and overlap work is bounded | **Gap, now fixed** | `overlap.rs` compares the shared array prefix and caps changes at `MAX_CHANGES`; `tests/overlap_shifting.rs` |
| Provenance is fallible rather than silently substituting a value, and covers every property of the effective request | **Gap, now fixed** | `provenance.rs` returns `ProvenanceError`; generation and effective quirks are included |
| A quirk assertion's diff identity distinguishes scope and category | **Gap, now fixed** | `ledger/diff/contract.rs` keys by surface, operation, scope and category; `tests/semantic_diff_quirk_identity.rs` |
| Retention keeps the newest generations, readers are pinned against retention, a post-reference failure is reported as published, and verification bounds manifest, count, aggregate bytes and streamed size | **Gap, now fixed** | `publication/retain.rs`, `lock.rs`, `publish.rs`, `verify.rs`, `artifact.rs` |
| A contribution has a reviewable candidate identity, an independent review bound to it, and an explicit lifecycle | **Gap, now fixed** | `identity/candidate.rs`, `review.rs`, `contribution.rs`, `contribution/github.rs` |
| Probe outcomes never turn a failure into a missing capability | **Gap, now fixed** | `probe.rs`, `probe/execute.rs`; `tests/probe_execution.rs` |
| A research run is bounded and cannot write accepted knowledge or extend its budget | **Gap, now fixed** | `research.rs`; `tests/research_runner.rs` |
| Durable tasks fence stale attempts and reconcile on restart | **Gap, now fixed** | `maintenance.rs`; `tests/maintenance_lifecycle.rs` |

Still open: the MSRV `1.85.0` build, `cargo deny` and `cargo machete` could not
be executed in the audit environment; live-provider probes remain
unauthorized; and the Norte blockers listed in `upstream-blockers.md` remain
real.
