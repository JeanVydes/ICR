# 0007: Publication policy

> **Superseded in its automation details by [0016](0016-harness-independent-engine.md).**
> The enduring rule is that review and merge authority belong to Git hosting;
> this record's research-run publication policy is historical.

## Decision

Automated data changes and software modification have separate authorities.
Knowledge automation never edits executable code, schemas, validation rules, CI
or security configuration.

## Reason

A researcher that can both discover facts and change the validator that checks
them has effectively asserted anything it wishes. Separating the authorities
keeps the evidence standard intact.

## Consequences

- Automated knowledge publication is disabled until a precise policy is
  authorized.
- A successful run or a green CI check does not authorize publication.
- Publication credentials are unavailable to research agents and untrusted CI.

## Invariants

Automatic merging, once enabled, applies only to eligible knowledge changes that
pass every required check and review.
