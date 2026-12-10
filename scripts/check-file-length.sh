#!/usr/bin/env bash
#
# Enforces the per-file line limit on Rust sources.
#
# The limit is 300 physical lines. A short ratchet in ratchet.txt may allow a
# specific existing file to stay above it, but a ratchet value can only shrink:
# raising one to accommodate growth fails the check.

set -euo pipefail

cd "$(dirname "$0")/.."

limit=300
ratchet=scripts/file-length-ratchet.txt
status=0

declare -A allowed=()
if [ -f "$ratchet" ]; then
  while read -r count path; do
    case "$count" in ''|'#'*) continue ;; esac
    allowed["$path"]="$count"
  done < "$ratchet"
fi

while IFS= read -r file; do
  lines="$(wc -l <"$file")"
  cap="${allowed[$file]:-$limit}"
  if [ "$lines" -gt "$cap" ]; then
    printf '%s has %s lines, over its limit of %s\n' "$file" "$lines" "$cap" >&2
    status=1
  elif [ -n "${allowed[$file]:-}" ] && [ "$lines" -lt "$cap" ]; then
    printf '%s is now %s lines; lower or remove its ratchet entry of %s\n' \
      "$file" "$lines" "$cap" >&2
    status=1
  fi
done < <(grep -rl --include='*.rs' . crates/)

exit "$status"
