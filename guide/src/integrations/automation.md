# Automation and CI

Automation should pin a Git base revision, validate structured inputs, call
ICR's deterministic operations, capture machine-readable outputs and exit
status, and stop on any failed precondition. It should not parse ambiguous
progress prose as an acceptance signal.

Normal CI uses synthetic fixtures and needs no provider credentials. It checks
schemas, registry validity, proposal/candidate behavior, semantic preservation,
examples and deterministic snapshot generation and verification. Provider research and paid requests
belong to separately authorized external workflows, not ordinary repository
CI.

The Git host remains responsible for branch protection, reviews, permissions
and merges. An automation can prepare a branch or report, but ICR does not
grant it authority to accept or publish knowledge.
