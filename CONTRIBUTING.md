# Contributing

ICR separates software contributions from knowledge contributions.

Both use the same authoritative repository and validation pipeline, but they
have different security and review requirements.

## 1. Integration line

main is the sole permanent integration branch.

Do not introduce dev, staging or maintenance as permanent development branches.

Published revisions are identified through commits and release manifests, not
long-lived branches.

## 2. Software contributions

Start from current origin/main.

Create one temporary branch for a coherent objective:

- feat/\<objective>
- fix/\<objective>
- refactor/\<objective>
- docs/\<objective>
- ci/\<objective>

Inspect existing active workstreams before creating another branch.

Coordinate overlapping changes.

Run the applicable verification gates.

Open a reviewed PR against main.

Do not push directly to protected main.

Merging requires maintainer authorization.

## 3. Knowledge contributions

Knowledge changes require evidence, explicit applicability and schema
validation.

Human contributors may propose data changes through pull requests.

Research automation produces structured proposals and submits them to the
integration authority.

Automated researchers do not receive direct repository write access.

The integrator groups compatible proposals into a temporary maintenance branch.

Do not create one PR for every discovered property, agent or probe.

Do not group unrelated changes merely to reduce PR count.

## Unified knowledge contribution process

All published knowledge changes enter main through pull requests.

Human contributors edit canonical Registry records and provide supporting
evidence.

Automated researchers submit structured proposals. The integration authority
validates their preconditions and materializes accepted candidate changes
through pull requests.

Both origins use the same semantic diff, deterministic checks, evidence review
and verification requirements.

Contributors are not required to use the research harness or manually create
internal proposal records.

Independent review runs against the exact candidate revision. Changes to the
candidate invalidate earlier acceptance unless an explicitly verified
review-reuse policy applies.

Draft pull requests cannot be merged. Manual report-only and proposal-only runs
do not create pull requests.

Automatic merging is disabled by default. If explicitly authorized later, it
applies only to eligible contributions that satisfy all required checks,
reviews and publication preconditions.

No researcher may bypass this process or directly publish changes to main.

## 4. Review requirements

Review the semantic diff, not only the textual diff.

Confirm that:

- Entities and references are valid.
- Sources are traceable.
- Claims match their evidence and applicability.
- Unknown values have not been invented.
- Contradictions have not been silently overwritten.
- No secrets or private data are published.
- Generated artifacts remain reproducible.
- Historical states remain reconstructible.

Software changes, schema changes, new wire semantics and security changes
require explicit architectural review.

## 5. Automated publication

Automated data publication is disabled until the maintainer explicitly
authorizes a defined policy.

A successful agent run does not authorize publication.

A successful CI run does not replace review of epistemic correctness.

Automation may subsequently integrate eligible low-risk data changes under a
narrowly scoped policy.

The policy must not permit changes to executable code, schemas, validation
rules, CI, credentials or security configuration.

Publication credentials are not available to research agents or untrusted CI
jobs.

## 6. Concurrent development

The orchestrator owns remote branch publication and pull requests.

Subagents may use local worktrees or temporary integration branches when
necessary.

Do not publish every subagent's branch.

Integrate accepted work into the authoritative branch for the objective.

Resolve shared contracts before parallel implementation.

## 7. Interruption safety

Commit coherent checkpoints.

Push accepted work to the active remote branch regularly.

Record the exact published commit, unfinished objectives and verification
status.

Do not preserve unfinished work by merging it prematurely into main.

Do not rely on stashes or detached HEADs as the sole record of implementation
progress.

## 8. Branch retirement

After a successful merge:

- Verify the resulting main and CI.
- Confirm that meaningful changes are preserved.
- Delete redundant temporary remote branches.
- Remove clean, unnecessary worktrees.
- Prune stale references.
- Update the local integration reference.

Before deleting a historical branch, verify ancestry, patch equivalence or
semantic supersession as appropriate.

Check whether the repository is shallow before relying on ancestry.

Do not restore historical branches solely because their original commit IDs
are absent after a squash or rebase.

Do not use force pushes or destructive resets as routine recovery.

## 9. Releases

Registry data releases and software releases have independent version
lifecycles.

A release manifest identifies the schema version, exact dataset revision,
artifact digests and relevant upstream semantic version.

All published artifacts must be reproducible from their recorded inputs.

Do not publish a snapshot from dirty or uncommitted source files.

## 10. Architectural changes

Significant changes to package boundaries, canonical types, durable formats,
authority, security or resolution semantics require an architectural decision
record.

Do not introduce another framework or authority to simplify one implementation
task.

Read AGENTS.md and the relevant architecture specification before contributing.
