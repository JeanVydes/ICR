#!/usr/bin/env python3
"""An independent consumer of an ICR snapshot.

Uses only the Python standard library: it proves the generated JSON is usable
without Rust or Norte.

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
