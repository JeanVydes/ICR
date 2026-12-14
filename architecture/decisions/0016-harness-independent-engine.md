# 0016: Harness-independent knowledge engine

**Status: Accepted. Supersedes decisions 0005, 0010 and 0014, and retires the
operational portions of decisions 0006, 0007, 0011 and 0013.**

## Decision

ICR is a typed, deterministic knowledge, evidence, contribution, validation,
integration, resolution, snapshot generation and verification engine. Acquisition
and execution of research are external responsibilities. Contributors of every kind use the
same open formats and domain rules. Git is the canonical authority for accepted
knowledge.

## Context

The previous architecture proposed an internal research harness, provider
probe campaigns, durable task execution and GitHub lifecycle services. These
responsibilities duplicate capabilities in external harnesses and Git hosting,
increase dependencies and security surface, and make ICR depend on one
contribution strategy. They are unnecessary to preserve the useful domain
contracts for evidence, proposals, validation, resolution and deterministic
snapshots.

## Consequences

- Remove task stores, schedulers, workers, agent/model runners, provider
  execution adapters, operational webhooks and PR administration from ICR.
- Keep experiment specifications and recorded observations as descriptive
  contribution data; never execute them in the engine.
- Keep the Rust library, CLI and public JSON Schemas as interoperable views of
  the same engine.
- Make partial integration domain-aware, explicit and guarded by preconditions.
- Use Git branches, PR reviews, permissions and merge for collaboration and
  authorization.
- Generate canonical snapshots deterministically from accepted Git revisions.
- Keep future plugins, MCP servers and non-Rust clients external and unprivileged
  adapters over the same contracts.

## Invariants

Evidence is not assumed authentic merely because a digest verifies. Unknown is
not unsupported. Omission is not deletion. Conflicts are not silently
overwritten. A proposal candidate is not published knowledge. No contributor
harness has a privileged domain status.
