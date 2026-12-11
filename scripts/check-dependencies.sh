#!/usr/bin/env bash
#
# Enforces the approved workspace dependency graph from resolved metadata.
#
# The checks read `cargo metadata`, never Cargo manifest text: a manifest can
# declare one thing and resolve another through features or workspace patches.

set -euo pipefail

cd "$(dirname "$0")/.."

metadata_file="$(mktemp)"
trap 'rm -f "$metadata_file"' EXIT
cargo metadata --format-version 1 --locked >"$metadata_file"
export ICR_METADATA_FILE="$metadata_file"

python3 - <<'PYTHON'
import json
import os
import sys

with open(os.environ["ICR_METADATA_FILE"], encoding="utf-8") as file:
    meta = json.load(file)
packages = {package["id"]: package for package in meta["packages"]}
members = set(meta["workspace_members"]) & set(packages)
by_name = {packages[member]["name"]: packages[member] for member in members}
problems = []

FORBIDDEN_REACHABLE = {"norte-code", "norte-code-cli", "terminalui", "raep"}
# The ICR core now owns narrowly scoped operational adapters: SQLite stores
# execution state, reqwest performs bounded live probes, and Axum accepts
# authenticated GitHub events. These do not own accepted Registry knowledge.
FORBIDDEN_CORE_DIRECT = {"icr-maintenance", "sqlx", "hyper"}
APPROVED_MEMBERS = {"icr", "icr-cli"}
NORTE_ORIGIN = "https://github.com/JeanVydes/Norte"


nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}


def direct_dependencies(package):
    node = nodes[package["id"]]
    return {
        packages[dep["pkg"]]["name"]
        for dep in node["deps"]
        if any(kind["kind"] is None for kind in dep["dep_kinds"])
    }


def reachable(root, banned):
    seen = set()
    visited = set()
    stack = [root]
    while stack:
        current = stack.pop()
        if current in visited:
            continue
        visited.add(current)
        for dependency in nodes[current]["deps"]:
            target = packages[dependency["pkg"]]
            if target["name"] in banned:
                seen.add(target["name"])
            stack.append(dependency["pkg"])
    return seen


# One Norte revision, from one authorized Git source.
norte_sources = {
    package["source"]
    for package in packages.values()
    if package["name"].startswith("norte") and package.get("source")
}
norte_git = {source for source in norte_sources if source.startswith("git+")}
for source in norte_git:
    if not source.removeprefix("git+").startswith(NORTE_ORIGIN):
        problems.append(f"Norte resolved from an unauthorized source: {source}")
revisions = set()
for source in norte_git:
    for part in source.split("?"):
        for fragment in part.split("#"):
            if fragment.startswith("rev="):
                revisions.add(fragment.removeprefix("rev="))
if len(revisions) != 1:
    problems.append(f"Norte resolved from {len(revisions)} revisions: {sorted(revisions)}")

unapproved = set(by_name) - APPROVED_MEMBERS
if unapproved:
    problems.append(f"unapproved workspace members: {sorted(unapproved)}")

core = by_name.get("icr")
if core is None:
    problems.append("the icr package is missing")
else:
    core_direct = direct_dependencies(core)
    for forbidden in sorted(FORBIDDEN_CORE_DIRECT & core_direct):
        problems.append(f"icr depends directly on {forbidden}")
    found = reachable(core["id"], FORBIDDEN_REACHABLE)
    if found:
        problems.append(f"icr reaches {sorted(found)}")

cli = by_name.get("icr-cli")
if cli is None:
    problems.append("the icr-cli package is missing")
else:
    if "icr" not in direct_dependencies(cli):
        problems.append("icr-cli must depend on icr")
    found = reachable(cli["id"], FORBIDDEN_REACHABLE)
    if found:
        problems.append(f"icr-cli reaches {sorted(found)}")

if problems:
    sys.exit("dependency check failed:\n  " + "\n  ".join(problems))
print("dependency graph ok")
PYTHON
