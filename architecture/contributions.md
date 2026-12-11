# Contributions

This document owns the contribution pipeline. Other documents reference it
rather than restating it.

## One pipeline

Every authoritative knowledge change enters `main` through a pull request.
This holds for human contributors, maintainers, scheduled research agents,
manual runs, webhook-triggered research, discovery and verification workers.

```
Human edits canonical JSON ─┐
                            ├─ PR candidate dataset ─ semantic diff ─ deterministic checks
Agent proposal ─ integration ┘                                      ─ independent review
                                                                    ─ verification (as required)
                                                                    ─ authorization ─ merge
```

A research origin affects attribution, not the standard of evidence. There is
no privileged path for first-party agents.

## Origins and artifacts

- A **proposal** is machine-produced intent with preconditions, useful for
  concurrent research and optimistic integration.
- A **candidate dataset** is the validated application of proposed changes.
- A **pull request** is the reviewable repository contribution.
- A **semantic change set** normalizes what the candidate changed.
- A **review report** assesses the candidate.
- A **published revision** is the accepted state on protected main.

A proposal is not a published revision, and a draft PR is not an approved one.

## Contribution policy

A run declares one policy: `ReportOnly`, `ProposalOnly`, `DraftPullRequest` or
`ReviewPullRequest`. There is deliberately no `DirectMain` or `SkipVerification`
variant: publication authority is not a research authority.

| Mode          | Research | Proposal artifact   | PR           | Changes to main  |
| ------------- | -------- | ------------------- | ------------ | ---------------- |
| Report only   | Yes      | Optional in report  | No           | No               |
| Proposal only | Yes      | Yes                 | No           | No               |
| Draft PR      | Yes      | Yes                 | Draft        | No               |
| Review PR     | Yes      | Yes                 | Review-ready | After acceptance |

A draft PR is not a dry run: it creates a branch and remote artifact.

## Batching

The integrator groups compatible proposals into one coherent PR by semantic
scope, conflict risk and independent reviewability. It does not open a PR per
property, keep one permanent PR for everything, or create an empty PR for a run
that found nothing.

## Independent review

The reviewer runs separately from the researcher, receives the candidate, base
records, referenced evidence, verification results and policy (not the
researcher's persuasion as proof), and produces typed findings and an outcome:
`Accepted`, `ChangesRequested` or `Inconclusive`. Executing the reviewer and
failing operationally is a failed run, not a semantic verdict. Accepted reviews
cannot contain unresolved blocking findings, enforced by the domain model.

Acceptance binds to an exact candidate revision and digest. A new candidate
commit invalidates it until review runs again; review caching waits for a later,
explicitly verified policy.

## Verification requirements derive from the change

Display-name correction needs source inspection; a price change needs
applicable official pricing evidence; a new offering needs availability and
endpoint evidence; stream framing or reasoning continuity need the
corresponding raw protocol or continuation verification; a new wire or schema
change needs architectural review. The reviewer may request verification, but
the executor determines the outcome. Missing budget is not evidence of support:
the contribution stays pending or inconclusive.

## Deterministic checks and agentic review

Both are required. A deterministic pass (schema, typed parsing, references,
evidence, digests, scope, security, reproducibility) cannot establish semantic
truth, and an excellent review cannot make an invalid dataset acceptable.

The pipeline runs deterministic validation first; expensive review is not spent
on a dataset that has already failed.

## Untrusted contributors

PR content is untrusted data. The trusted reviewer runs trusted code from an
approved revision, never contributor scripts, builds or dependencies, and never
in a process holding inference or publication credentials.

| Context                      | Authority                                           |
| ---------------------------- | --------------------------------------------------- |
| Untrusted PR CI              | No paid API secrets or publication credentials      |
| Trusted independent reviewer | Bounded research access; no arbitrary PR execution   |
| Verification executor        | Scoped provider credentials                         |
| Review reporter              | Publishes checks or findings                        |
| Publication integrator       | Authorized repository integration                   |
| Release publisher            | Authorized snapshot publication                     |

Even a PR that edits `AGENTS.md`, reviewer instructions, schemas or validation
rules must not alter the trusted reviewer evaluating it.

## Classification

Content is classified by actual modified paths, not by a PR label. Knowledge-only
changes touch approved paths such as `registry/` and approved evidence locations,
never `crates/`, `architecture/`, `research/policies/`, `.github/`, `scripts/`,
`Cargo.toml` or `Cargo.lock`.

## Merge policy

Automatic merging is disabled initially. Once the review mechanism is validated
and the maintainer authorizes a precise policy, only eligible low-risk knowledge
PRs may merge automatically, and never past required checks. New wires, schema
changes, validator or security changes, dispute resolution without sufficient
evidence, identity reassignment and destructive removals always require
maintainer authorization.

## Implemented contract

The domain types live in `crates/icr/src/contribution.rs`,
`contribution/github.rs` and `review.rs`; the candidate identity lives in
`identity/candidate.rs`; the CLI exposes `icr integrate` and `icr review`.

A candidate is identified by what it is: `CandidateId` is the base revision
plus the canonical digest of the candidate dataset. An approval binds to that
identity, so a candidate changed after review is a different candidate even
under the same proposal id. `integrate()` returns the identity alongside the
candidate, and `ReviewReport::accepts` checks it.

A review is a separate artifact produced by a separate actor. `ReviewReport`
carries the candidate it reviewed, `ReviewerIdentity` (with the model profile
when the review was model-assisted), typed `ReviewFinding`s and a closed
`ReviewOutcome`. `ReviewReport::check` refuses an acceptance that still holds a
blocking finding, and refuses a report about another candidate. This is a
controlled decision boundary, not a proof: machine-checkable properties are
enforced by validation, and the reviewer's judgement covers what a validator
cannot decide.

A contribution has an explicit lifecycle, not a set of independent flags:
`ContributionState` is `Submitted`, `Validated`, `UnderReview`, `Reviewed`,
`Approved`, `Rejected`, `Conflicted`, `Integrated`, `Published` or `Superseded`.
`ContributionState::integrate` only moves an approval of exactly that candidate,
and `publish` only moves an integration of exactly that revision, so
integration without review and publication without integration are
unrepresentable.

The GitHub adapter is an interface to this pipeline, never a second authority.
`DeliveryLog::admit` makes a duplicate delivery idempotent, reports a replayed
identity with different content as `Conflicting`, and refuses a proposal whose
base is not the pull request's base. Attribution differs between a human and an
automated actor; the proposal kind and the standard of evidence do not.

Still not implemented: opening or merging pull requests from ICR, webhook
authentication, and the contributor-side tooling. Those are operational work
behind this contract, and none of them can bypass it.
