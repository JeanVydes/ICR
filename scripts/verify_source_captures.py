#!/usr/bin/env python3
"""Offline check for Markdown source references in a semantic proposal (POSIX).

Usage: python3 scripts/verify_source_captures.py CORPUS EVIDENCE PROPOSAL < index.json
The private index maps revision IDs to {file, url, effective_url}. Use relative
file names and the original capture log where available. A reconstructed index
only checks consistency. Neither URLs nor hashes authenticate a source or
establish a claim. No network access, acquisition or candidate validation.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def read_capture(root, name):
    parts = name.split("/")
    if any(part in ("", ".", "..") for part in parts) or "\\" in name:
        raise ValueError("invalid relative capture path")
    # Pin each directory by descriptor, including during concurrent renames.
    flags = os.O_RDONLY | os.O_NOFOLLOW
    fd = os.open(root, flags | os.O_DIRECTORY)
    try:
        for part in parts[:-1]:
            child = os.open(part, flags | os.O_DIRECTORY, dir_fd=fd)
            os.close(fd)
            fd = child
        with os.fdopen(os.open(parts[-1], flags | os.O_NONBLOCK, dir_fd=fd), "rb") as f:
            if not stat.S_ISREG(os.fstat(f.fileno()).st_mode):
                raise ValueError("non-regular capture")
            return f.read()
    finally:
        os.close(fd)


def headings(data):
    """Exact ATX lines outside backtick/tilde fences, not a Markdown renderer."""
    found = {}
    fence = None
    for line, text in enumerate(data.decode("utf-8").split("\n"), 1):
        text = text.rstrip()
        if fence:
            if re.fullmatch(r" {0,3}" + fence[0] + "{" + str(len(fence)) + ",}", text):
                fence = None
        elif match := re.match(r" {0,3}(`{3,}|~{3,})", text):
            fence = match[1]
        elif re.match(r" {0,3}#{1,6}[ \t]", text):
            found.setdefault(text.lstrip(), []).append(line)
    return found


def verify(root, evidence, proposal, index):
    documents = {}
    lines = []
    for change in proposal["changes"]:
        for ref in change["mutation"].get("evidence", []):
            if ref["kind"] != "source" or ref["locator"]["kind"] != "section":
                raise ValueError("only source section references are supported")
            key = ref["revision"]
            if key not in documents:
                entry = index[key]
                rev = evidence["revisions"][key]
                source = evidence["sources"][rev["source"]]
                if (entry["url"] != source["location"]["url"]
                        or entry["effective_url"] != rev["effective_url"]):
                    raise ValueError(f"URL mismatch: {key}")
                data = read_capture(root, entry["file"])
                if hashlib.sha256(data).hexdigest() != rev["digest"]:
                    raise ValueError(f"digest mismatch: {key}")
                documents[key] = headings(data)
            title = ref["locator"]["heading"]
            matches = documents[key].get(title, [])
            if len(matches) != 1:
                raise ValueError(f"{key}: {title!r}: {len(matches)} matches")
            lines.append((key, matches[0], title))
    if not documents or set(documents) != set(index):
        raise ValueError("expected a nonempty index of exactly the referenced revisions")
    return lines


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("corpus", "evidence", "proposal"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        refs = verify(args.corpus,
                      json.loads(args.evidence.read_bytes(), object_pairs_hook=unique),
                      json.loads(args.proposal.read_bytes(), object_pairs_hook=unique),
                      json.load(sys.stdin, object_pairs_hook=unique))
    except (ValueError, OSError, KeyError, TypeError, AttributeError) as exc:
        sys.exit(f"capture check failed: {exc}")
    for revision, number, heading in sorted(set(refs)):
        print(f"{revision}:{number}: {heading}")
    print(f"{len({r[0] for r in refs})} revisions, {len(refs)} references, "
          f"{len(set(refs))} distinct locators verified")
