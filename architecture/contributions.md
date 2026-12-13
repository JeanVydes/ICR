# Contribution contracts

Knowledge contributions use a single deterministic path, regardless of whether
the author is a person, script, agent, service or CI job:

```text
base revision + evidence/observations + proposal
                    |
                 validate
                    |
       integrate with preconditions
                    |
         candidate + semantic diff
                    |
      explicit materialization in Git
                    |
        external review and merge
```

## Proposal contract

A proposal identifies the exact base revision and affected domain entities. Its
mutations carry explicit preconditions describing the expected prior state.
Knowledge mutations refer to evidence and declare applicability and scope.
Structural additions, corrections, disputes and removals are distinct actions;
deletion cannot be inferred from omitted fields.

Integration validates proposal structure, base identity, preconditions,
references, evidence links, domain uniqueness and the resulting whole registry.
It produces a candidate bound to its base and content digest. Repeating the
operation with the same inputs yields the same result. Reusing an identity for
different candidate content is an error.

## Partial contributions and semantic collections

The domain defines the identity and merge semantics of every collection. An
ordered sequence keeps order; an identity map is keyed by its domain key; a set
uses its element identity; a record list uses a stable domain identity that does
not depend on optional fields or array position. Collections that require unique
identity reject duplicates. No general JSON-array merge heuristic may define
domain semantics.

A partial update changes only the addressed knowledge. Omitted schema IDs,
claims, evidence, operations, scopes and history remain intact. Conflicting
mutations fail preconditions or produce an explicit dispute; no last-write-wins
merge is allowed.

## Concurrent proposals

Two contributors may investigate the same revision independently. The Git host
provides branch and review collaboration. ICR validates each proposal against
its declared revision. After another contribution changes the base, a stale
proposal must be reviewed against the new state, rebased or reformulated, and
integrated again. ICR does not coordinate contributors with locks or a task
queue.

## Review and authority

A candidate identity binds base revision and resulting content. A review report
can be checked against that identity and can record structural, evidentiary,
methodological and security findings. It does not confer repository write or
merge rights. Git hosting controls approval, branch protection and merge.

Candidate export is for local inspection and reproducibility. Canonical
publication derives only from accepted registry content at a Git revision.
Integration and candidate verification require the Registry files on disk to
match the declared Git revision exactly, including the complete file set; a
locally edited or extra file cannot be attributed to that base. Candidate
exports retain the proposal and candidate identity, then reproduce the
candidate by replaying the proposal instead of embedding a second Registry.
