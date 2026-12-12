# Contribution workflow

Knowledge follows one path:

```text
base registry + evidence/observations + proposal
                       ↓
          deterministic validation/integration
                       ↓
              candidate and semantic diff
                       ↓
        explicit materialization in a Git branch
                       ↓
              external review and merge
```

Record the full base Git revision. Use public schemas, keep provenance and
scope, formulate explicit preconditions and mutations, validate, inspect the
semantic diff, then submit a normal pull request. Git hosting owns approval and
merge; ICR does not create or approve pull requests.

Any contributor may use the CLI, Rust library or JSON contracts directly.
Research strategy, model, tools and harness are outside the domain. Code,
schema and documentation changes follow normal Git review and do not use a
knowledge proposal.
