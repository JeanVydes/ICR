# Contributing

ICR accepts software, documentation, schema and knowledge contributions.
Knowledge changes have evidence and semantic validation requirements; code and
documentation changes use the ordinary Git workflow. Read [AGENTS.md](AGENTS.md)
and [ARCHITECTURE.md](ARCHITECTURE.md) first.

## Knowledge contribution workflow

1. Start from a clean Git revision and record its full commit ID as the base.
2. Inspect the relevant registry records and public schemas.
3. Gather sources or externally executed observations. Preserve provenance,
   applicable scope, times and limitations. Never store credentials.
4. Create a proposal JSON using the public schema. Declare target identities,
   base revision, preconditions and explicit mutations.
5. Run proposal integration against that exact registry and revision. Resolve
   validation errors; do not weaken the validator.
6. Inspect the candidate identity and semantic diff. Check that prior claims,
   schema IDs and evidence survive partial updates.
7. Materialize the validated candidate explicitly and verify it by reloading
   and validating the result.
8. Include the proposal/evidence artifacts needed to reproduce the change in
   the pull request. Explain evidence quality, scope, unknowns and conflicts.
9. Rebase or reformulate if the base changed. Revalidate after any change to
   the proposal or candidate.
10. Request normal Git-host review. ICR does not create, approve or merge the
    pull request.

The CLI and Rust library call the same domain integration engine. The schemas
are public so contributors using Python, shell, CI, another harness or a human
editor can construct the same documents. See the [proposal guide](guide/src/contribution/proposals.md)
and [external integration guide](guide/src/integrations/overview.md).

## Evidence and research

Research may be probabilistic and performed by any external method. The record
ICR receives must distinguish what a source states, what an experiment
observed, what can be concluded and what remains unknown. State whether a
result came from documentation, raw protocol, a named SDK/version, semantic
verification, transport testing or fixtures. Fixtures do not prove current
remote behavior; a valid digest does not prove evidence authenticity.

Use synthetic data. Do not expose credentials, private user data or unapproved
provider responses. Avoid unapproved spend and destructive requests. Sanitize
artifacts before contribution. Do not repeat an ambiguous non-idempotent action
just to obtain a cleaner result. See the [evidence](guide/src/contribution/evidence.md)
and [probe](guide/src/contribution/probes.md) guides.

## Software and documentation contributions

Use a focused branch and submit a reviewable pull request. Keep changes scoped,
preserve the library/CLI boundary and avoid adding execution, scheduling,
provider clients, daemon services, credentials or harness-specific APIs.

For code, reuse domain primitives, use typed errors and add regression tests.
For schemas, change the normative type and regenerate; do not hand-edit a
generated schema. For documentation, verify links and commands against the
actual CLI. Run formatting, lint, unit/integration/doctests, schema drift,
registry validation, example checks, documentation build and dependency/security
gates required by CI.

## Review

Reviewers inspect both textual and semantic diffs. Confirm the base/candidate
identity, preconditions, references, source locators, evidence quality, scope,
interpretation, conflicts, preservation of prior knowledge, secret handling and
reproducibility. A review report may record findings against a candidate; Git
hosting retains approval and merge authority. See the [review checklist](guide/src/contribution/reviewing.md).

## Releases and publication

Candidate exports are local/review artifacts and do not mean knowledge is
published. Canonical snapshots are generated reproducibly from accepted Git
revisions. Do not publish from dirty or uncommitted inputs. Verify manifests,
schema version, source revision and artifact digests before distribution.

## Architectural changes

Changes to canonical types, integration semantics, source-of-truth boundaries,
security or package responsibilities require an architecture decision. Update
normative documentation and examples with the implementation. Do not introduce
a parallel store, lifecycle, framework or compatibility wrapper for removed
runtime behavior.
