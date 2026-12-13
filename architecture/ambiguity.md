# Ambiguity: invalidity versus uncertainty

The Registry must contain what it knows, including what it does not agree on.
Validation therefore rejects malformed representations and violations of
structural invariants, but not epistemic uncertainty.

## The distinctions

| Situation | Representation | Accepted by validation |
| --- | --- | --- |
| Structurally invalid record | Fails typed parsing (bad identifier, unknown field, empty evidence) | No |
| Internally inconsistent contract declaration | Same quirk category, different payloads, *identical* scopes | No |
| Mutually incompatible executable quirks | Overlapping scopes under the requested conditions | Yes; resolution reports `Ambiguous` and the SDK projection refuses |
| Legitimate disputed knowledge | `Knowledge::Disputed`, or scoped quirk assertions | Yes |
| Overlapping applicability | Scopes that can both apply to a request | Yes |
| Contradictory evidence | Two alternatives under one scope, each with its own evidence | Yes |
| Insufficient evidence | `Knowledge::Unknown` | Yes |
| Multiple valid but incompatible effective contracts | `ResolutionOutcome::Ambiguous` | Yes; no executable projection |

## Rules

- Two quirk assertions of one category with *identical* scopes are
  structurally inconsistent: no evidence could ever select between them, so the
  declaration is rejected (`RegistryError::IncompatibleQuirks`).
- The same assertions with *overlapping but different* scopes are preserved.
  Resolution reports `Ambiguous` when the requested conditions still leave both
  applicable, and `Resolved` when the request restricts a field so that only one
  applies (`records::applies_to`).
- `Knowledge::Unknown` never becomes a negative assertion. An unknown property
  is neither supported nor unsupported.
- An executable projection (a Norte `VendorProfile`) is built only from effective
  quirks; incompatible ones fail it explicitly rather than being combined.

## Why `Ambiguous` is reachable

At checkpoint `a710d80`, validation rejected every contract whose assertions
held two payloads of one category, so `Ambiguous` could not be produced for a
validated Registry and was effectively an unreachable state. The cause was an
overly strict validator, not a meaningless outcome: it conflated structural
inconsistency with epistemic conflict. The validator now rejects only the
former, and `crates/icr/tests/ambiguity.rs` demonstrates all seven required
cases through public paths.
