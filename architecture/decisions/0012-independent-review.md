# 0012: Independent review

## Decision

Research and contribution review are separate execution authorities.

## Reason

A researcher assessing its own proposal has neither independent evidence
assessment nor the detachment to report its own gaps. Review also runs against
the exact candidate, not the researcher's narrative.

## Consequences

- The reviewer receives candidate, base, evidence, verification results and
  policy.
- Review is configured independently, with its own instructions and model
  profile.
- Acceptance binds to a candidate revision and digest; a new commit invalidates
  it.
- Blocking findings cannot coexist with an accepted outcome.

## Invariants

No agent can approve its own proposal.
