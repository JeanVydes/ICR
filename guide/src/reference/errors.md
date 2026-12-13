# Identifiers and errors

Use the canonical identifier types and syntax declared by the current schemas.
Do not invent identifiers by hand when a constructor or schema rule exists.
Identifiers are stable domain identities, not descriptions of a contributor,
agent, tool or run.

Validation and integration errors should be treated as structured failures.
Do not skip a failed reference, duplicate identity, stale base, unmet
precondition or invalid candidate. Correct the input, prepare a new proposal against the current Git revision,
then rerun the complete deterministic pipeline. The CLI exits nonzero when an
operation fails; callers should preserve stderr and machine-readable output for
diagnosis without logging secrets.
