# Security model

ICR is a local library and CLI that processes untrusted files. It has no
listening service, webhook endpoint, credential store, task queue or research
execution boundary.

## Assets and trust boundaries

Assets include canonical registry content, evidence and observations, proposal
and review files, candidate outputs, schemas and published snapshot manifests.
Inputs may originate from public documentation, provider responses, external
tools, CI, agents or arbitrary contributors. All are untrusted until reviewed.

## Threats

- Fabricated, misattributed, stale or mis-scoped evidence.
- Secrets and private data embedded in requests, responses, logs or artifacts.
- Malformed, oversized, deeply nested or duplicate-key JSON.
- Path traversal, symlink escape, partial writes or artifact replacement.
- Stale preconditions, duplicate identities or proposals that erase knowledge.
- Dependency compromise and inconsistent generated schemas or snapshots.
- Prompt injection or malicious instructions embedded in source documents.

## Required controls

Validate at file boundaries and enforce size/depth limits. Resolve references
and semantic invariants before integration. Bind proposals and review reports to
revision/candidate identities. Keep snapshot artifact paths within their output
root. Candidate materialization refuses to replace an existing destination.
Treat external text as data. Never
interpret a valid digest as proof that evidence is genuine or adequate.

Use synthetic requests and redact secrets before saving artifacts. Research
contributors own authorization, spend, cleanup and external side effects. CI
and tests must not require provider credentials or perform paid research.

## Authority

Git hosting controls write access, approval and merge. Candidate verification
and review reports do not grant those permissions. Accepted Git history is the
source of truth; snapshots are reproducible derived artifacts.
