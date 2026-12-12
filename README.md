# Inference Contract Registry

An open, evidence-backed registry of AI inference contracts, provider
capabilities, model offerings, protocol compatibility and observed API behavior.

ICR is designed for developers building inference SDKs, AI applications, agent
runtimes and provider-independent infrastructure.

## Why

A model name is insufficient to configure a reliable inference client.

The same model may be offered by different providers through different
protocols, with different capabilities, authentication requirements, limits and
behavioral deviations.

ICR records these distinctions and associates technical claims with verifiable
evidence.

## What ICR describes

- Providers, models and commercial offerings.
- API surfaces and wire contracts.
- Operations, capabilities, modalities and limits.
- Streaming and reasoning behavior.
- Protocol deviations.
- Authentication requirements without credentials.
- Pricing and availability.
- Sources, observations and verification results.
- Historical knowledge changes.

## Design

Knowledge, not execution.

Evidence, not assumptions.

Revisions, not overwrites.

Concurrent research, controlled integration.

ICR reuses the shared inference vocabulary of Norte SDK while maintaining
independent knowledge and evidence semantics.

The Registry does not require Norte Code.

Published data is language-independent and does not require the maintenance
harness.

## Architecture

The workspace contains:

- `icr`: the knowledge, evidence, integration, publication, probe and durable
  maintenance core.
- `icr-cli`: the command-line composition and operational entry points.

The canonical dataset is maintained in Git.

Versioned JSON snapshots, reference documentation and semantic change reports
are derived from that dataset.

## Evidence

A documented capability is not necessarily a verified capability.

ICR distinguishes published documentation, observed API behavior, successful
verification, uncertainty and contradictory evidence.

The scope and limitations of verification are preserved.

## Maintenance

The maintenance runtime provides SQLite task admission, durable schedules,
transactional webhook delivery tracking, fenced worker leases, restart recovery,
raw SubQ probes, separate Norte SDK probes, evidence-backed candidates, GitHub
review ingestion and approval-gated snapshot publication. The implemented CLI
workflows and their operational limits are documented in [docs/operations.md](docs/operations.md).

The scheduler and worker dispatch through a provider-neutral task executor
registry. Provider adapters own their credentials and wire details; the current
SubQ adapter reads `SUBQ_API_KEY`, while the generic evidence, candidate and
publication pipeline receives normalized probe reports. Provider observations
remain pending review rather than automatically changing accepted knowledge.

## Project status

Core Registry, durable maintenance and candidate contribution workflows are
implemented. Live-provider behavior is verified only by explicit live runs;
ordinary CI does not require provider credentials. Architecture documents
remain normative for the trust boundaries, while [docs/operations.md](docs/operations.md)
describes the current executable commands.

## Development

Read AGENTS.md, ARCHITECTURE.md and CONTRIBUTING.md before making changes.

The architecture directory contains the normative specifications.

## Security

Do not publish credentials, private provider responses or account-specific
secrets.

See SECURITY.md for the security model and vulnerability-reporting process.

## License

MIT.
