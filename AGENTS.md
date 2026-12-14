# AGENTS.md

Instructions for people and coding agents working in the Inference Contract
Registry. ICR is a knowledge and contribution engine; it is not an investigator
runtime.

## Start here

Read [ARCHITECTURE.md](ARCHITECTURE.md), then choose the applicable path:

- Knowledge contribution: [contribution overview](guide/src/contribution/overview.md),
  [evidence](guide/src/contribution/evidence.md), and
  [proposals](guide/src/contribution/proposals.md).
- Knowledge correction or dispute: [corrections and conflicts](guide/src/contribution/corrections.md).
- Review: [review guide](guide/src/contribution/reviewing.md).
- Rust/code change: [CONTRIBUTING.md](CONTRIBUTING.md) and the relevant
  architecture specification.
- Schema change: modify the normative Rust/domain type first, regenerate with
  `icr schema`, inspect the schema diff and update examples.
- Documentation change: document existing behavior, verify command examples,
  links and schema examples.

## Non-negotiable knowledge rules

- Never invent knowledge, sources, evidence, observations, identifiers or dates.
- Never extrapolate a capability from a model name, provider branding or
  compatibility claim.
- Unknown is not unsupported, false, absent or zero.
- Omitted fields in a partial contribution do not delete prior information.
- Do not alter accepted registry knowledge outside the validated proposal and
  candidate flow.
- Do not present fixtures as real observations or as current remote behavior.
- Do not claim SDK verification unless the named SDK and version were used.
- HTTP success alone does not establish semantic capability.
- Evidence integrity/digest does not establish authenticity or sufficiency.
- Do not publish credentials, private responses or personal data.
- Do not weaken schema or validation rules to admit a contribution.

## Engineering boundaries

- No agents, model selection, tool dispatch, research execution, probes over
  network, schedules, workers, operational databases, webhooks or provider
  credentials in ICR.
- Keep contribution formats open and language independent. Do not privilege a
  harness or contributor type.
- Git is canonical authority. Candidates and snapshots are derived outputs.
- Reuse the shared upstream inference types where their semantics match; do not
  modify Norte as a side effect.
- Keep the CLI a thin adapter over the library. Do not duplicate domain rules.
- Preserve deterministic validation, integration, resolution, snapshot generation
and verification.
- Represent conflicts and stale preconditions explicitly; never use
  last-write-wins.
- Avoid unnecessary dependencies. Preserve the declared MSRV and safety policy.

## Commit attribution

Use the repository's configured human Git identity only when authorized; do
not override author or committer or create synthetic identities. Do not add
generated Co-authored-by trailers. Before a delegated commit, run
`python3 scripts/check_commit_attribution.py identities` and check the complete
message with `message <file>`; before a branch push, audit the full proposed
range, not only its subjects. Never rewrite protected or published history.

## Development gates

Use the repository's current verification script and applicable workspace
checks. Add regression coverage for changed behavior, including adversarial
inputs and preservation of existing knowledge. Do not run paid provider
requests in ordinary tests or CI. Confirm that schemas are generated without
drift and examples remain valid.
