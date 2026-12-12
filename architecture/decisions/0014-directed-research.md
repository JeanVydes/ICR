# 0014: Directed research

> **Superseded by [0016](0016-harness-independent-engine.md).** Research
> direction and execution belong to external contributors; this document is
> historical.

## Decision

Research supports operator-directed natural-language instructions and
structured objectives through the same bounded execution mechanism.
Comprehensive investigations may be decomposed into authorized, budgeted tasks.
Neither natural-language instructions nor research planning grants additional
execution or publication authority.

## Reason

The Registry must serve both routine maintenance and specific investigations:
a suspected quirk, a tweet, an issue, a user report, or a full provider
discovery. Restricting research to predefined categories would force a new agent
definition for every question, while a separate execution path for directed
research would duplicate the runner.

## Consequences

- `ResearchTaskSpec` carries an objective, scope, bounded optional instructions
  and leads.
- Instructions supplement the agent strategy; they never replace policy.
- Leads are investigative starting points, not evidence.
- Prompt input (inline, file or stdin) is mutually exclusive and produces one
  internal representation.
- A `ResearchPlan` may decompose a large objective; the host validates and
  budgets it, and `icr run plan` inspects without executing.
- Child tasks share the parent's authorized budget.

## Invariants

The objective determines what to investigate, the prompt provides direction, the
model performs research, the host controls authority, and evidence determines
what can become knowledge.
