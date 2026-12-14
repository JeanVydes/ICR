#!/usr/bin/env bash
#
# The one verification entry point, shared by local development and CI.

set -euo pipefail

cd "$(dirname "$0")/.."

cargo +stable fmt --all -- --check

cargo +stable clippy \
  --workspace \
  --all-targets \
  --all-features \
  --locked \
  -- -D warnings

cargo test \
  --workspace \
  --all-features \
  --locked

cargo test \
  --workspace \
  --no-default-features \
  --locked

cargo test \
  --workspace \
  --doc \
  --all-features \
  --locked

# The declared MSRV, built from the lockfile rather than trusted.
cargo +1.85.0 build --workspace --locked

cargo deny check
cargo machete

python3 examples/contribution/proposal-cases.py
python3 scripts/test_verify_registry_dataset.py
python3 -B scripts/test_knowledge_pr.py
python3 -B scripts/test_verify_source_captures.py
python3 -B scripts/test_repository_evidence.py
