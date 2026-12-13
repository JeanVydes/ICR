# Inference Contract Registry

ICR is an open, evidence-backed knowledge engine for inference APIs. It records
providers, models, offerings, API surfaces, wire contracts, capabilities,
limitations, observed behavior, uncertainty and the evidence supporting each
claim.

ICR turns externally produced research into structured, reviewable knowledge.
It does not run researchers, probes, agents, schedules or provider requests.
People, scripts, CI, Norte Code, other harnesses and direct library consumers
use the same contribution formats and validation rules.

## What ICR does

- Loads and validates a registry against typed domain rules and public JSON
  Schemas.
- Resolves contracts deterministically for an offering, surface, operation,
  scope and time.
- Represents sources, source revisions, evidence, observations, claims,
  applicability and contradictory knowledge.
- Validates and integrates proposals against an explicit Git base revision,
  preserving knowledge omitted from a partial contribution.
- Produces deterministic candidates, semantic diffs and language-independent
  snapshots.

## What ICR does not do

ICR does not acquire evidence or execute experiments. It does not manage model
credentials, choose research models, run agents, schedule work, receive
webhooks, create pull requests or authorize Git merges. External contributors
own those activities. Git is the canonical authority for accepted knowledge;
candidate and snapshot artifacts are derived from a declared revision.

## Principles

Knowledge, not execution. Evidence, not assumptions. Revisions, not overwrites.
Concurrent research, controlled integration. Contribution contracts, not
contributor runtimes. Harness independence. Deterministic knowledge processing.

## Use the CLI

Build the workspace with the repository's supported Rust toolchain, then use
the CLI against a registry checkout:

```sh
cargo run --locked -p icr-cli -- validate registry
cargo run --locked -p icr-cli -- inspect --offering <offering-id>
cargo run --locked -p icr-cli -- resolve --offering <offering-id> \
  --surface <surface-id> --operation generation --as-of 2026-01-01T00:00:00Z
cargo run --locked -p icr-cli -- schema schema
cargo run --locked -p icr-cli -- export --registry registry --output dist  # dist must not exist
cargo run --locked -p icr-cli -- verify dist
```

The contribution path is: prepare evidence and a proposal JSON document, run
`icr integrate --registry registry --revision <base-revision> proposal.json`,
inspect the returned candidate identity and semantic changes, then materialize
the reviewed candidate through the documented library/CLI interface and submit
the resulting Git change for review. Validation, resolution and integration do
not silently edit the canonical registry. See the [contribution guide](guide/src/contribution/overview.md)
and [CLI reference](guide/src/reference/cli.md) for the exact formats and
available operations.

## Repository map

- `crates/icr/`: typed knowledge, evidence, validation, resolution, proposal
  integration, semantic diff, and deterministic snapshot generation and
  verification.
- `crates/icr-cli/`: CLI composition over the public domain library.
- `registry/`: canonical dataset, versioned only through Git.
- `schema/`: public language-independent JSON Schemas generated from domain
  types.
- `examples/`: synthetic, non-canonical contribution fixtures.
- `architecture/`: normative design and architecture decisions.
- `guide/`: contributor book in ordinary Markdown (mdBook is optional to read).

## Contributing

Start with [AGENTS.md](AGENTS.md), then follow the applicable section of
[CONTRIBUTING.md](CONTRIBUTING.md). Knowledge contributions must use evidence,
an explicit base revision and a validated proposal. Code and documentation
changes use the normal Git workflow and do not require a knowledge proposal.

## Security

Never commit credentials, private responses or personal data. Treat registry,
proposal, evidence and review JSON as untrusted input. See
[SECURITY.md](SECURITY.md) before handling external artifacts.

## License

MIT.
