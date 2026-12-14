#!/usr/bin/env python3
"""Offline check for source sections and Git file references in a semantic proposal (POSIX).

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
from html.parser import HTMLParser
from subprocess import CalledProcessError

from repository_evidence import verify_file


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
            data = f.read(16 * 1024 * 1024 + 1)
            if len(data) > 16 * 1024 * 1024:
                raise ValueError("capture exceeds 16 MiB")
            return data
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


class HtmlHeadings(HTMLParser):
    """Record heading text and its opening tag line; never execute HTML."""

    def __init__(self):
        super().__init__()
        self.current = None
        self.found = {}

    def handle_starttag(self, tag, attrs):
        if re.fullmatch("h[1-6]", tag):
            self.current = (tag, self.getpos()[0], [])

    def handle_data(self, data):
        if self.current and data.strip() != "Copy Anchor Link":
            self.current[2].append(data)

    def handle_endtag(self, tag):
        if self.current and tag == self.current[0]:
            _, line, parts = self.current
            self.current = None
            self.found.setdefault("".join(parts).strip(), []).append(line)


def verify(root, evidence, proposal, index, repositories=None):
    git_files = {}
    documents = {}
    lines = []
    for change in proposal["changes"]:
        for ref in change["mutation"].get("evidence", []):
            if ref["kind"] != "source":
                raise ValueError("this verifier accepts source references, not observations")
            key = ref["revision"]
            rev = evidence["revisions"][key]
            location = evidence["sources"][rev["source"]]["location"]
            if ref["locator"]["kind"] == "repository_file":
                lines.append((key, *verify_file(
                    rev, location, ref["locator"], repositories or {}, git_files)))
                continue
            if ref["locator"]["kind"] != "section" or location.get("kind", "web") != "web":
                raise ValueError("expected web section or repository file")
            if key not in documents:
                entry = index[key]
                if (entry["url"] != location["url"]
                        or entry["effective_url"] != rev["effective_url"]):
                    raise ValueError(f"URL mismatch: {key}")
                data = read_capture(root, entry["file"])
                if hashlib.sha256(data).hexdigest() != rev["digest"]:
                    raise ValueError(f"digest mismatch: {key}")
                if entry.get("format", "markdown") == "markdown":
                    documents[key] = headings(data)
                elif entry["format"] == "html":
                    parser = HtmlHeadings()
                    parser.feed(data.decode("utf-8"))
                    parser.close()
                    documents[key] = parser.found
                else:
                    raise ValueError("unsupported capture format")
            title = ref["locator"]["heading"]
            matches = documents[key].get(title, [])
            if len(matches) != 1:
                raise ValueError(f"{key}: {title!r}: {len(matches)} matches")
            lines.append((key, matches[0], title))
    if not lines or set(documents) != set(index):
        raise ValueError("expected references and exactly the cited web captures")
    return lines


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("corpus", "evidence"):
        parser.add_argument(name, type=Path)
    parser.add_argument("proposal", nargs="+", type=Path)
    parser.add_argument("--repositories", type=Path, help="trusted JSON map: repository URL to local checkout")
    args = parser.parse_args()
    try:
        changes = [change for path in args.proposal
                   for change in json.loads(path.read_bytes(), object_pairs_hook=unique)["changes"]]
        refs = verify(args.corpus,
                      json.loads(args.evidence.read_bytes(), object_pairs_hook=unique),
                      {"changes": changes},
                      json.load(sys.stdin, object_pairs_hook=unique),
                      json.loads(args.repositories.read_bytes(), object_pairs_hook=unique)
                      if args.repositories else {})
    except (CalledProcessError, ValueError, OSError, KeyError, TypeError, AttributeError) as exc:
        sys.exit(f"capture check failed: {exc}")
    for revision, number, heading in sorted(set(refs)):
        print(f"{revision}:{number}: {heading}")
    print(f"{len({r[0] for r in refs})} revisions, {len(refs)} references, "
          f"{len(set(refs))} distinct locators verified")
