#!/usr/bin/env bash
# Re-run a proposal against the PR base and prove its materialization matches registry/.
set -euo pipefail

if [[ -z "${GITHUB_BASE_SHA:-}" ]]; then
  echo "GITHUB_BASE_SHA is required" >&2
  exit 2
fi
BASE="$GITHUB_BASE_SHA"
ROOT="$(git rev-parse --show-toplevel)"
TMP="$(mktemp -d)"
cleanup() {
  git -C "$ROOT" worktree remove --force "$TMP/base" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

changed_registry="$(git -C "$ROOT" diff --name-only "$BASE" HEAD -- registry/)"
changed_proposals="$(git -C "$ROOT" diff --name-only "$BASE" HEAD -- 'contributions/proposals/*.json')"
if [[ -z "$changed_registry" && -z "$changed_proposals" ]]; then
  echo "No Registry contribution changes to verify."
  exit 0
fi
if [[ -z "$changed_registry" || -z "$changed_proposals" ]]; then
  echo "Registry changes and a contributions/proposals/*.json document must be submitted together." >&2
  exit 1
fi
mapfile -t proposals <<<"$changed_proposals"
if [[ "${#proposals[@]}" -ne 1 ]]; then
  echo "One proposal per Registry-changing pull request is required; split independent proposals." >&2
  exit 1
fi
python3 - "$ROOT" "$BASE" "$ROOT/${proposals[0]}" <<'PY'
import json, pathlib, subprocess, sys
root, base, new_path = pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
document = json.loads(new_path.read_text())
proposal_id = document.get('id')
paths = subprocess.run(
    ['git', '-C', str(root), 'ls-tree', '-r', '--name-only', base, 'contributions/proposals/'],
    check=True, capture_output=True, text=True,
).stdout.splitlines()
for relative in paths:
    old = json.loads(subprocess.run(
        ['git', '-C', str(root), 'show', f'{base}:{relative}'],
        check=True, capture_output=True, text=True,
    ).stdout)
    if old.get('id') == proposal_id:
        old_content, new_content = dict(old), dict(document)
        old_content.pop('base', None)
        new_content.pop('base', None)
        if old_content != new_content:
            raise SystemExit(
                f'proposal identity {proposal_id} is already bound to different content in {relative}'
            )
PY

cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- validate "$ROOT/registry"
git -C "$ROOT" worktree add --quiet --detach "$TMP/base" "$BASE"
cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- integrate \
  --registry "$TMP/base/registry" --revision "$BASE" \
  "$ROOT/${proposals[0]}" --output "$TMP/candidate.json" > "$TMP/integration.json"
cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- candidate-verify \
  "$TMP/candidate.json" --registry "$TMP/base/registry" >/dev/null
cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- candidate-materialize \
  "$TMP/candidate.json" --registry "$TMP/base/registry" --output "$TMP/generated-registry" >/dev/null
cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- validate "$TMP/generated-registry" >/dev/null
cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- diff \
  "$TMP/generated-registry" "$ROOT/registry" --from "$BASE" --to "$(git -C "$ROOT" rev-parse HEAD)" \
  > "$TMP/materialized-diff.json"
python3 - "$TMP/materialized-diff.json" <<'PY'
import json,sys
with open(sys.argv[1]) as f: diff=json.load(f)
if diff.get('changes'):
    raise SystemExit('checked-in registry differs from the proposal-derived candidate')
PY
