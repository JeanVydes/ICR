"""Select one proposal or a replayable two-commit campaign for the CI gate."""

import json
import pathlib
import re
import subprocess
import sys

SIMPLE = "contributions/proposals/"
CAMPAIGN = "contributions/first-campaign/"


def git(*args):
    return subprocess.check_output(["git", *args])


def paths(*args):
    return {name.decode() for name in git(*args).split(b"\0") if name}


def changes(base, head):
    return paths("diff", "--no-renames", "--name-only", "-z", base, head, "--", SIMPLE, CAMPAIGN)


def layout(files):
    if len(files) == 1 and re.fullmatch(SIMPLE + r"[^/\r\n]+\.json", next(iter(files))):
        return next(iter(files)), None, None
    prefix = min(files).rsplit("/", 1)[0] + "/"
    if re.fullmatch(CAMPAIGN + r"[a-zA-Z0-9_.-]+/", prefix):
        # The first staged campaigns used both spellings. Keep the exact
        # reviewed commit as the base instead of regenerating its digest.
        for first in ("proposal.json", "structure-proposal.json"):
            names = (first, "semantic-proposal.json", "review.json")
            if files == {prefix + n for n in names}:
                return tuple(prefix + n for n in names)
    raise ValueError("expected one proposal or one complete structural, semantic and review bundle")


def read(revision, path):
    if not git("ls-tree", revision, "--", path).startswith(b"100644 blob "):
        raise ValueError(f"expected a regular tracked document at {revision}:{path}")
    data = git("show", f"{revision}:{path}")
    if revision == "HEAD":
        live = pathlib.Path(path)
        if any(part.is_symlink() for part in (live, *live.parents)) or data != live.read_bytes():
            raise ValueError(f"uncommitted document changes: {path}")
    return json.loads(data)


def select(base):
    files = changes(base, "HEAD")
    registry = paths("diff", "--name-only", "-z", base, "HEAD", "--", "registry/")
    if not files and not registry:
        return ()
    if not files or not registry:
        raise ValueError("Registry changes and proposal documents must be submitted together")
    first, second, review = layout(files)
    previous = paths("ls-tree", "-r", "--name-only", "-z", base, "--", SIMPLE, CAMPAIGN)
    if files & previous:
        raise ValueError("existing contribution documents are immutable")
    ids = {read(base, p)["id"] for p in previous if p.endswith(".json")
           and (p.startswith(SIMPLE) or p.endswith(("/proposal.json", "/structure-proposal.json", "/semantic-proposal.json")))}
    structure = read("HEAD", first)
    if structure["base"] != base or structure["id"] in ids:
        raise ValueError("stale proposal base or reused proposal identity")
    if not second:
        return (first,)
    semantic = read("HEAD", second)
    stage = semantic["base"]
    if semantic["id"] in ids | {structure["id"]}:
        raise ValueError("reused semantic proposal identity")
    if (not re.fullmatch("[0-9a-f]{40}", stage)
            or git("rev-list", "--parents", "-n", "1", stage).decode().split() != [stage, base]
            or subprocess.call(["git", "merge-base", "--is-ancestor", stage, "HEAD"]) != 0):
        raise ValueError("staging commit must be a direct child of base and ancestor of HEAD")
    if changes(base, stage) != {first} or changes(stage, "HEAD") != {second, review}:
        raise ValueError("staging proposal must be unchanged and precede semantic edits and review")
    read("HEAD", review)
    return first, stage, second, review


def check_report(report):
    if report["report_outcome"]["outcome"] != "accepted" or report["blocking"] != 0:
        raise ValueError("campaign requires an accepted report without blocking findings")


if __name__ == "__main__":
    try:
        if sys.argv[1] == "--check-report":
            check_report(json.loads(pathlib.Path(sys.argv[2]).read_bytes()))
        else:
            for field in select(sys.argv[1]):
                print(field)
    except (KeyError, ValueError, TypeError) as error:
        sys.exit(f"invalid contribution: {error}")
