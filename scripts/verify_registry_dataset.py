#!/usr/bin/env python3
"""Require a materialized candidate to match the canonical Registry dataset."""

import pathlib
import sys


def dataset(root):
    root = pathlib.Path(root)
    if not root.is_dir() or root.is_symlink():
        raise ValueError(f"dataset root is not a real directory: {root}")
    files = {}
    for path in root.rglob("*"):
        if path.is_symlink():
            raise ValueError(f"dataset contains a symbolic link: {path.relative_to(root)}")
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError(f"dataset contains a non-file entry: {path.relative_to(root)}")
        files[path.relative_to(root).as_posix()] = path.read_bytes()
    return files


def verify(candidate, canonical, allowed_paths):
    allowed = set(allowed_paths)
    candidate_files = dataset(candidate)
    canonical_files = dataset(canonical)
    for label, files in (("materialized candidate", candidate_files), ("canonical Registry", canonical_files)):
        if set(files) != allowed:
            missing = sorted(allowed - set(files))
            extra = sorted(set(files) - allowed)
            raise ValueError(f"{label} file set differs from Git allowlist; missing={missing}, extra={extra}")
    for name in sorted(allowed):
        if candidate_files[name] != canonical_files[name]:
            raise ValueError(f"materialized candidate differs from canonical Registry at {name}")


def main(argv):
    if len(argv) != 4:
        raise SystemExit("usage: verify_registry_dataset.py <candidate-dir> <canonical-dir> <git-allowlist>")
    allowlist = pathlib.Path(argv[3]).read_text().splitlines()
    if not allowlist or any(not path.startswith("registry/") for path in allowlist):
        raise SystemExit("Git allowlist must contain the tracked registry/ files")
    allowed = [path.removeprefix("registry/") for path in allowlist]
    try:
        verify(argv[1], argv[2], allowed)
    except (OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
    print("materialized candidate exactly matches the Git-allowed canonical Registry dataset")


if __name__ == "__main__":
    main(sys.argv)
