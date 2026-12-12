# Operational workflows

This document describes the current `icr` command paths. The SQLite database under
`.icr/` is operational state; Git remains the authority for accepted Registry
history.

## Prepare SQLite

The operational store links system SQLite to keep the Rust 1.85 MSRV without
using the older copy bundled by `rusqlite`. This checkout's host image has no
SQLite development package, which is why earlier commands needed the ignored
`work/sqlite-patched` build output. The version-controlled setup script obtains
official SQLite 3.55.0 source, verifies its SHA-256 and builds it under a
generated temporary prefix (or `ICR_SQLITE_PREFIX`). That directory is
generated locally and is not needed in a clean checkout.

```sh
eval "$(scripts/setup-sqlite.sh)"
```

`scripts/check.sh` runs the setup automatically. CI uses the same script.

## Capture a live SubQ research run

The SubQ adapter reads `SUBQ_API_KEY` from its process environment. It sends
bounded synthetic requests to SubQ, fetches a filtered set of
official documentation pages without credentials, runs the raw HTTP probes and
the separate Norte Chat and Responses adapters, and writes the sanitized report.
Request/response bytes are content-addressed and included as sidecars in the
candidate publication. Files and conversations created by probes are tracked
for cleanup.

```sh
export SUBQ_API_KEY='…'
cargo run --locked -p icr-cli -- subq-probe \
  --output work/subq-probe-evidence.json
```

To run through the durable task path, use the current Registry `HEAD` as the
base revision, admit a task, then start the scheduler:

```sh
REV=$(git rev-parse HEAD)
cargo run --locked -p icr-cli -- subq-research \
  --database .icr/operations.sqlite --id subq-run-2026-12-11 \
  --base-revision "$REV" --registry registry
cargo run --locked -p icr-cli -- scheduler \
  --database .icr/operations.sqlite \
  --registry registry \
  --output-dir work/maintenance-runs \
  --workers 1 --lease-seconds 900
```

A task is tied to its immutable base revision. If the repository `HEAD` changes,
re-admit work against the new revision. A crashed or expired running task becomes
indeterminate rather than being replayed blindly because a provider may already
have performed an external effect. Exact duplicate task identities with the
same base and payload are harmless; reusing an identity for different input is
an error.

A schedule stores its interval, caller-supplied JSON executor payload and base
revision in SQLite (`schedule --payload path/to/task.json`). Due occurrences
are admitted transactionally with stable identities, so restarts and repeated
polls do not create duplicate ticks. Update the schedule when the Registry base
changes.

## Candidate review and publication

A live research task creates an evidence-only proposal and a candidate dataset.
The candidate is integrated against the task's exact base, semantically diffed,
published to a private candidate snapshot, and verified. Its status remains
`pending_independent_review`; no live observation automatically promotes a
knowledge claim.

To request review, `open-pull-request` builds an isolated Git worktree from the
candidate base, materializes the exact candidate Registry, pushes a deterministic
candidate branch, and opens a draft PR. It never merges. Set `GITHUB_TOKEN` for
the GitHub REST operation and use the configured Git remote for push access.

Run the webhook receiver behind a TLS-terminating ingress. Set
`GITHUB_WEBHOOK_SECRET` in the server environment. Configure explicit
repository and reviewer allowlists:

```sh
export GITHUB_WEBHOOK_SECRET='…'
cargo run --locked -p icr-cli -- serve-webhook \
  --listen 127.0.0.1:8080 \
  --allow-repository JeanVydes/ICR \
  --allow-reviewer approved-reviewer
```

Webhook signatures are checked over the original bounded request bytes. Delivery
identity and payload digest are persisted together. Review events are accepted
only when the allowlisted reviewer is not the PR author and the review covers
the current candidate head, base and candidate identity. A later
`changes_requested` or dismissed event revokes that review's approval.

`publish-candidate` checks the current remote base/head, durable candidate-ref
binding, exact PR number, candidate evidence bundle and a current independent
approval before publishing a verified snapshot to the requested output path. It
does not modify accepted Git history or merge a PR.

## Fixture verification and generated data

`research` runs a bounded, preconfigured verification against recorded response
fixtures. It is useful for offline verification and is not evidence of current
provider behavior. Use `subq-probe` or `subq-research` for live observations.

`schema` regenerates committed JSON schemas, `validate` validates the canonical
Registry, and `export`/`verify` publish or check deterministic Registry
snapshots. The repository verification entry point is `scripts/check.sh`; CI
also runs dependency, file-length, schema-drift and Registry-validation checks.
