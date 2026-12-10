# Architecture

Inference Contract Registry is a versioned, evidence-backed knowledge system for inference APIs.

## 1. Architectural invariants

The Registry describes inference; Norte executes inference.

General inference vocabulary belongs upstream in Norte. Registry-specific knowledge, evidence and operational semantics belong here.

Published knowledge is independent of the maintenance system.

Git is the authoritative history of published knowledge.

Research is concurrent. Integration is controlled and semantically validated.

## 2. Packages

### icr

Owns the knowledge domain, identifiers specific to the Registry, evidence relationships, validated datasets, deterministic resolution, proposal application, semantic diffs and snapshot generation.

It must not own network clients, paid inference execution, webhooks, scheduling, credentials or operational persistence.

### icr-maintenance

Owns source retrieval, research execution, probe execution, operational state, triggers, scheduling and publication coordination.

It uses Norte for inference and existing transport primitives.

It consumes icr operations rather than reimplementing validation, resolution or integration.

It is created when its first functional responsibility exists, not to complete the directory tree.

### icr-cli

The composition root.

Parses external configuration, constructs dependencies and exposes operations through CLI, scheduled execution and optional maintenance-server entry points.

It must not own domain rules.

## 3. Dependency direction

icr-cli depends on icr and optionally icr-maintenance.

icr-maintenance depends on icr and Norte.

icr depends on the minimum required Norte semantic vocabulary.

No dependency points from Norte into ICR.

No dependency points from the knowledge core into maintenance.

## 4. Knowledge model

The Registry separates provider identity, model identity, model revision, provider offering, API surface, wire family, protocol route and inference operation.

Known inference semantics reuse Norte types.

Registry knowledge wrappers express established, unknown and disputed information.

Evidence is referenced independently of the properties it supports.

Conditions define the applicable region, tier, deployment, operation, execution mode and temporal scope where relevant.

## 5. Authoritative representation

Typed JSON documents form the canonical dataset.

A complete dataset is validated as a coherent graph of entities and relationships.

Git preserves its historical states.

Published snapshots and semantic change reports are deterministic projections.

The system does not maintain a second editable ledger of knowledge.

## 6. Research pipeline

Triggers produce admitted research tasks.

Tasks read immutable Registry revisions.

Research agents use a bounded Norte-based inference loop and narrowly scoped tools.

Source retrieval and verification produce evidence.

Research produces structured proposals, never direct edits to published knowledge.

Independent review evaluates proposal quality.

The integration authority checks preconditions, resolves compatible changes, preserves contradictions and validates the complete candidate state.

Publication is a separately authorized operation.

## 7. Operational persistence

Operational storage contains tasks, runs, attempts, leases, checkpoints, budgets and candidate references.

It is not authoritative for published knowledge.

A stopped or unavailable maintenance system must not prevent consumption of a previously published snapshot.

## 8. Verification

Raw protocol probes observe provider behavior independently of the codec being evaluated.

SDK integration probes test a particular client implementation.

Probe results have explicit outcomes and scoped evidence.

Neither fixtures nor documentation alone constitute successful live verification.

## 9. Security boundaries

External sources, webhooks, vendor payloads and model output are untrusted.

Execution authority belongs to the host, not the research model.

Credentials are supplied through authorized host configuration and never included in public records.

Publication authority is isolated from research authority.

## 10. Normative specifications

The architecture directory defines detailed domain ownership, upstream reuse, knowledge semantics, evidence, resolution, ledger integration, maintenance, verification, security, publication and contributions.

These specifications refine this document without introducing conflicting authorities.

Architectural changes must update the corresponding authoritative specification and record their rationale.

## 11. Evolution

Prefer extending the existing mechanism over adding parallel mechanisms.

A new provider speaking an existing wire should primarily require data and evidence.

A missing general inference semantic should be resolved upstream in Norte.

A new crate requires a demonstrated dependency or lifecycle boundary.

No future feature justifies making the current implementation more complex without an actual requirement.
