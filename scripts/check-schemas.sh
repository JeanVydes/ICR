#!/usr/bin/env bash
# Regenerate public schemas outside the checkout and fail on stale artifacts.
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cargo run --locked --manifest-path "$ROOT/Cargo.toml" --bin icr -- schema "$TMP/schema"
diff -ru "$ROOT/schema" "$TMP/schema"
