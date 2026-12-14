# 0007: Publication policy

> **Partially superseded by [0016](0016-harness-independent-engine.md).** The
> separation between knowledge authority and Git-hosted review remains current.

## Decision

Git hosting controls review, approval and merge of every authoritative Registry
change. Knowledge evidence cannot authorize changes to executable code, schemas,
validation rules, CI or security configuration.

## Reason

A contributor that can both assert facts and weaken the checks for those facts
would collapse evidence and authority into one. Reviewable Git changes keep
those decisions separate.

## Consequences

- A candidate or successful verification does not grant merge permission.
- Git hosting applies the repository's access controls and review policy.
- The deterministic snapshot is derived from accepted Registry content at a Git
  revision; it does not create a second authority.
