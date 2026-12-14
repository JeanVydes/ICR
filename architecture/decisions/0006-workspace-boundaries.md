# 0006: Workspace boundaries

> **Partially superseded by [0016](0016-harness-independent-engine.md).** The
> package responsibilities and acyclic dependency rule remain current.

## Decision

The workspace contains `icr` and `icr-cli`, each with a meaningful, compilable
responsibility. The CLI depends on the library; the library does not depend on
the CLI.

## Reason

The core knowledge engine should be usable without command-line concerns. Git
hosting and external research tools own collaboration and operational workflows.

## Consequences

- `icr-cli` → `icr`.
- `icr` → domain and serialization dependencies, including Norte's shared
  semantic types; it has no server, database or HTTP client dependency.
- Additional crates require an architectural decision.

## Invariants

The dependency graph is acyclic and checked from `cargo metadata`, not by
matching manifest text.
