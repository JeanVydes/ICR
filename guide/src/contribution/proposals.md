# Proposals and partial updates

A proposal names its base revision, target entities, preconditions, mutations,
knowledge changes and evidence references. Use the current schema as the
normative shape; do not copy a hand-written shape from an old PR. Validate
references, applicability and the resulting full registry through ICR.

Use additions for new identities, knowledge changes for claims, explicit
corrections or disputes for revised/conflicting information, and explicit
removal only when deletion is intended and preconditions hold. A missing field
in a partial input means “not addressed,” never “delete.” Preserve schema IDs,
claims, evidence, operations and scope that the contribution does not target.

Collection identity comes from the domain. Do not rely on array positions or
optional attributes. Duplicate identities are invalid where the model requires
uniqueness. Reordered lists should not create false identity changes.

Integrate against the declared Git revision, review the candidate identity and
semantic diff, and re-run integration whenever the base or proposal changes. A
stale precondition must be resolved explicitly, not bypassed by last-write-wins.

`examples/contribution/proposal-cases.py` runs thirteen complete synthetic
proposals through the real `proposal-validate`, `integrate` and
`candidate-verify` CLI commands. The cases cover each new record type,
documented and experimental capabilities, quirks, evidence attachment,
contradiction, correction, partial operation updates and dispute resolution.
For every case it asserts the expected semantic change category, target entity
and candidate value. The dispute case also materializes and resolves its
candidate, then exports and verifies a snapshot. The runner creates a temporary
Registry and Git repository and never modifies `registry/`.
