"""Verify repository_file references using explicitly trusted, local Git stores."""

import hashlib
import os
import re
import subprocess


def blob(repository, commit, path):
    if not re.fullmatch(r"[0-9a-f]{40}(?:[0-9a-f]{24})?", commit):
        raise ValueError("expected immutable commit ID")
    if "\\" in path or any(p in ("", ".", "..") for p in path.split("/")):
        raise ValueError("invalid repository path")

    def git(*args):
        return subprocess.check_output(
            ["git", "--no-replace-objects", "--literal-pathspecs", "-C", str(repository), *args],
            env={"PATH": os.environ["PATH"], "GIT_NO_LAZY_FETCH": "1",
                 "GIT_ALLOW_PROTOCOL": "", "GIT_TERMINAL_PROMPT": "0"},
        )

    if git("cat-file", "-t", commit) != b"commit\n":
        raise ValueError("not a commit")
    entry = git("ls-tree", "-z", commit, "--", path)
    header, _, name = entry.partition(b"\t")
    if name != path.encode() + b"\0" or not re.fullmatch(
            rb"100(?:644|755) blob [0-9a-f]{40}(?:[0-9a-f]{24})?", header):
        raise ValueError("repository path must be an exact regular file")
    oid = header.split()[-1].decode()
    if int(git("cat-file", "-s", oid)) > 16 * 1024 * 1024:
        raise ValueError("repository evidence exceeds 16 MiB")
    return git("cat-file", "blob", oid)


def verify_file(rev, location, locator, repositories, cache):
    path = location["path"]
    if location["kind"] != "repository" or locator["path"] != path:
        raise ValueError("repository locator/source mismatch")
    url = location["repository"]
    commit = rev["upstream_revision"]
    key = (url, commit, path)
    if key not in cache:
        data = blob(repositories[url], commit, path)
        lines = data.decode("utf-8").split("\n")
        cache[key] = (hashlib.sha256(data).hexdigest(), len(lines) - int(not lines[-1]))
    digest, size = cache[key]
    if digest != rev["digest"]:
        raise ValueError("repository file digest mismatch")
    first, last = locator["start_line"], locator["end_line"]
    if type(first) is not int or type(last) is not int or not 1 <= first <= last <= size:
        raise ValueError("repository file line range does not exist")
    return first, f"{path}:{first}-{last}"
