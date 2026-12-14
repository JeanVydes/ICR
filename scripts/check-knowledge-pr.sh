#!/usr/bin/env bash
# Replay one ordinary proposal or a structural + semantic campaign.
set -euo pipefail
if [[ "${GITHUB_EVENT_NAME:-}" == workflow_dispatch && -z "${GITHUB_BASE_SHA:-}" ]]; then
  GITHUB_BASE_SHA=$(git rev-parse --verify refs/remotes/origin/main)
elif [[ "${GITHUB_EVENT_NAME:-}" == workflow_dispatch &&
        "${GITHUB_BASE_SHA:-}" == "$(git rev-parse HEAD)" ]]; then
  echo "An explicit audit base cannot be the candidate itself" >&2
  exit 1
fi
if [[ ! "${GITHUB_BASE_SHA:-}" =~ ^[0-9a-f]{40}$ ]] ||
   [[ "$(git cat-file -t "$GITHUB_BASE_SHA")" != commit ]] ||
   ! git merge-base --is-ancestor "$GITHUB_BASE_SHA" HEAD; then
  echo "Expected the full base commit on the checked-out history" >&2
  exit 1
fi
cd "$(git rev-parse --show-toplevel)"
# A dirty local checkout cannot serve as a receipt for an exact Git revision.
if ! git diff --quiet HEAD -- registry/; then
  echo "Registry files must match the committed revision" >&2
  exit 1
fi
BASE="$GITHUB_BASE_SHA"
SCRIPTS="$(cd "$(dirname "$0")" && pwd)"
# The inaugural combined import is an exact, independently reviewed chain.
# Keep the normal single-campaign gate for every subsequent contribution.
FIRST_BASE=8f2b9034fd54de90d357212d7226ca11777330a4
FIRST_HEAD=6160a0584dcfa2a812b9f78d6da5412a2794c09e
FIRST_RECEIPT=contributions/first-campaign/acceptance
if [[ "$BASE" == "$FIRST_BASE" ]] &&
   git merge-base --is-ancestor "$FIRST_HEAD" HEAD &&
   [[ -f "$FIRST_RECEIPT/chain.json" ]]; then
  # No post-review changes to canonical knowledge or proposal payloads.
  git diff --exit-code "$FIRST_HEAD" HEAD -- registry/ contributions/first-campaign/ \
    ":(exclude)$FIRST_RECEIPT/**"
  cargo build --locked --bin icr
  python3 -B "$SCRIPTS/verify-first-campaign.py" "$FIRST_RECEIPT/chain.json" . \
    "${CARGO_TARGET_DIR:-target}/debug/icr" --reviews "$FIRST_RECEIPT/reviews" --require-sources
  exit 0
fi
TMP="$(mktemp -d)"
cleanup() {
  for path in stage base; do
    if [[ -d "$TMP/$path" ]]; then
      git worktree remove --force "$TMP/$path" >/dev/null 2>&1 || true
    fi
  done
  rm -rf "$TMP"
}
trap cleanup EXIT

# Do not hide a parser failure behind mapfile's exit status.
python3 "$SCRIPTS/knowledge_pr.py" "$BASE" > "$TMP/plan"
mapfile -t plan < "$TMP/plan"
case "${#plan[@]}" in
  0) echo "No Registry contribution changes to verify."; exit 0 ;;
  1|4) ;;
  *) echo "Invalid contribution plan" >&2; exit 1 ;;
esac

icr() { cargo run --locked --quiet --bin icr -- "$@"; }

replay() {
  local source="$1" revision="$2" proposal="$3" destination="$4" expected="$5" prefix="$TMP/$6"
  icr integrate --registry "$source" --revision "$revision" "$proposal" \
    --output "$prefix.json" > "$prefix.integration.json"
  icr candidate-verify "$prefix.json" --registry "$source"
  icr candidate-materialize "$prefix.json" --registry "$source" --output "$prefix.registry" >/dev/null
  icr validate "$prefix.registry" >/dev/null
  git ls-tree -r --name-only "$expected" -- registry/ > "$prefix.allowed"
  python3 scripts/verify_registry_dataset.py "$prefix.registry" "$destination" "$prefix.allowed"
}

check_sources() {
  if [[ -n "${ICR_CORPUS:-}${ICR_CAPTURE_INDEX:-}${ICR_REPOSITORIES:-}" ]]; then
    local -a args=()
    if [[ -n "${ICR_REPOSITORIES:-}" ]]; then args+=(--repositories "$ICR_REPOSITORIES"); fi
    python3 -B "$SCRIPTS/verify_source_captures.py" "${ICR_CORPUS:?}" registry/evidence.json \
      "$@" "${args[@]}" < "${ICR_CAPTURE_INDEX:?}"
  else
    echo "Source bytes NOT checked: no local capture index supplied."
  fi
}

icr validate registry
git worktree add --quiet --detach "$TMP/base" "$BASE"
if [[ "${#plan[@]}" == 1 ]]; then
  replay "$TMP/base/registry" "$BASE" "${plan[0]}" registry HEAD final
  check_sources "${plan[0]}"
  exit 0
fi

stage="${plan[1]}"
git worktree add --quiet --detach "$TMP/stage" "$stage"
replay "$TMP/base/registry" "$BASE" "${plan[0]}" "$TMP/stage/registry" "$stage" structural
replay "$TMP/stage/registry" "$stage" "${plan[2]}" registry HEAD final
identity="$(python3 -c 'import json,sys; c=json.load(open(sys.argv[1]))["candidate"]; print(c["base"]+"@"+c["digest"])' "$TMP/final.json")"
icr review "${plan[3]}" --candidate "$identity" --candidate-file "$TMP/final.json" \
  --registry "$TMP/stage/registry" > "$TMP/report.json"
# A coherent rejection is valid to the CLI but cannot satisfy the campaign gate.
python3 "$SCRIPTS/knowledge_pr.py" --check-report "$TMP/report.json"
echo "Review matches $identity; Git hosting controls independent authorization."
check_sources "${plan[0]}" "${plan[2]}"
