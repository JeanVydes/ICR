# Partial update example

Use the repository's synthetic contribution examples as executable references;
they are separate from `registry/` and make no claims about real providers.
Begin from the example's declared base, validate its proposal, integrate,
inspect the semantic diff, materialize and reload the candidate, then validate
and resolve it.

For a partial operation update, assert that omitted schema IDs, prior claims,
evidence and unaffected operations remain in the candidate. For contradictory
evidence, assert that the resulting representation preserves the dispute rather
than selecting the last write. See `examples/contribution/` for fixtures and
workspace tests that run them.
