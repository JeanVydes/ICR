#!/usr/bin/env python3
"""An independent implementation of the ICR canonical JSON contract.

It shares no code with the Rust implementation: it reads the golden documents,
re-serializes them by the documented rules, and compares the bytes and SHA-256
digests recorded in expected.json.

Usage: verify.py [fixture directory]
"""

import hashlib
import json
import pathlib
import sys

MAX_DEPTH = 128


def escape(text: str) -> str:
    """A JSON string with the contract's minimal escaping, in UTF-8."""
    out = ['"']
    short = {'"': '\\"', "\\": "\\\\", "\n": "\\n", "\r": "\\r", "\t": "\\t", "\b": "\\b", "\f": "\\f"}
    for character in text:
        if character in short:
            out.append(short[character])
        elif ord(character) < 0x20:
            out.append("\\u%04x" % ord(character))
        else:
            out.append(character)
    out.append('"')
    return "".join(out)


def canonical(value, depth=0) -> str:
    """The canonical text of a JSON value."""
    if depth > MAX_DEPTH:
        raise ValueError("too deep")
    if value is None:
        return "null"
    if value is True:
        return "true"
    if value is False:
        return "false"
    if isinstance(value, int):
        if not -(2**63) <= value < 2**63:
            raise ValueError("integer outside i64")
        return str(value)
    if isinstance(value, float):
        raise ValueError("floating-point numbers are not canonical")
    if isinstance(value, str):
        return escape(value)
    if isinstance(value, list):
        return "[" + ",".join(canonical(item, depth + 1) for item in value) + "]"
    if isinstance(value, dict):
        items = sorted(value.items(), key=lambda item: item[0].encode("utf-8"))
        return "{" + ",".join(
            escape(key) + ":" + canonical(item, depth + 1) for key, item in items
        ) + "}"
    raise ValueError(f"unsupported value: {value!r}")


def main() -> None:
    """Checks every golden fixture against the independent implementation."""
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent)
    expected = json.loads((root / "expected.json").read_text(encoding="utf-8"))
    checked = 0
    for path in sorted(root.glob("*.json")):
        if path.name == "expected.json":
            continue
        document = json.loads(path.read_text(encoding="utf-8"))
        text = canonical(document)
        digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
        case = expected[path.stem]
        if text != case["canonical"] or digest != case["sha256"]:
            raise SystemExit(f"mismatch for {path.name}")
        checked += 1
    if checked == 0:
        raise SystemExit("no fixtures found")
    print(f"verified {checked} golden canonical fixtures independently")


if __name__ == "__main__":
    main()
