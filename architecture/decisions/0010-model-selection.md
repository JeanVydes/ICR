# 0010: Model selection

> **Superseded by [0016](0016-harness-independent-engine.md).** ICR no longer
> selects models or runs research agents; this document is historical.

## Decision

Agents and model profiles are independent, and each run freezes its effective
configuration.

## Reason

An agent is a research strategy, not a vendor subscription. Binding it to one
commercial model prevents comparison, makes configuration change silently alter
behavior, and hardcodes model names into domain definitions.

## Consequences

- Runs select a named model profile: explicit override, agent default,
  deployment default, or a typed error.
- Profiles may be explicit connection configuration or Registry-backed, so the
  harness can bootstrap an empty Registry.
- The effective configuration is recorded per run; later profile changes only
  affect later runs.
- No intelligent routing is introduced.

## Invariants

A missing configuration never silently selects another provider.
