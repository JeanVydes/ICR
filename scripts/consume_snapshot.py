#!/usr/bin/env python3
"""An independent consumer of a published ICR snapshot.

Uses only the Python standard library: it proves the published JSON is usable
without Rust, Norte or the maintenance harness.

Usage: consume_snapshot.py <dist/registry.json>
"""

import json
import pathlib
import sys


def main() -> None:
    """Reads a snapshot and prints its offerings."""
    if len(sys.argv) != 2:
        raise SystemExit("usage: consume_snapshot.py <registry.json>")
    path = pathlib.Path(sys.argv[1])
    with path.open(encoding="utf-8") as file:
        registry = json.load(file)
    offerings = registry["offerings"]
    if not isinstance(offerings, dict):
        raise ValueError("Invalid offerings collection")
    for offering_id in sorted(offerings):
        print(offering_id)


if __name__ == "__main__":
    main()
