# 0005: Specialized maintenance

> **Superseded by [0016](0016-harness-independent-engine.md).** Retained only
> as decision history; its maintenance harness is not current architecture.

## Decision

Maintenance is a bounded, specialized research harness built directly on
Norte, with no Norte Code dependency.

## Reason

Research needs model inference, tools, source retrieval and verification, but
not a general-purpose agent runtime, persistent conversations or multi-agent
messaging. Reusing Norte keeps semantics shared; reusing Norte Code would drag
in an unrelated product's architecture and create a circular relationship.

## Consequences

- One runner executes every research role, configured by agent specification.
- Tools are narrow and host-authorized.
- Provider adapters are selected at the composition boundary.
- Decomposition into planned tasks reuses the same admission and budget.

## Invariants

The model never holds execution authority, and the harness cannot grant itself
resources or permissions.
