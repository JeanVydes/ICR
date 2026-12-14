"""Exercise a real immutable blob and mixed section/Git verification without commits."""

import hashlib
import subprocess
import tempfile
import unittest
from pathlib import Path

from verify_source_captures import verify


class RepositoryEvidence(unittest.TestCase):
    def setUp(self):
        root = Path(__file__).resolve().parents[1]
        sha = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"]).decode().strip()
        data = subprocess.check_output(["git", "-C", root, "show", sha + ":README.md"])
        self.repo = {"trusted": root}
        self.location = {"kind": "repository", "path": "README.md", "repository": "trusted"}
        self.locator = {"kind": "repository_file", "path": "README.md",
                        "start_line": 1, "end_line": 1}
        self.rev = {"source": "git", "upstream_revision": sha,
                    "digest": hashlib.sha256(data).hexdigest()}
        self.index = {"web": {"format": "html", "url": "u", "effective_url": "v",
                              "file": "page.html"}}
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.html = b"<h2>Title <b>with</b> text</h2>"
        (self.root / "page.html").write_bytes(self.html)
        self.evidence = {
            "sources": {"git": {"location": self.location},
                        "web": {"location": {"kind": "web", "url": "u"}}},
            "revisions": {"git": self.rev, "web": {"source": "web", "effective_url": "v",
                                                   "digest": hashlib.sha256(self.html).hexdigest()}}}
        self.refs = [{"kind": "source", "revision": "git", "locator": self.locator},
                     {"kind": "source", "revision": "web",
                      "locator": {"kind": "section", "heading": "Title with text"}}]

    def run_check(self):
        proposal = {"changes": [{"mutation": {"evidence": self.refs}}]}
        return verify(self.root, self.evidence, proposal, self.index, self.repo)

    def test_mixed(self):
        self.assertEqual(self.run_check(), [("git", 1, "README.md:1-1"),
                                            ("web", 1, "Title with text")])

    def test_invalid_lines(self):
        for start, end in [(0, 1), (2, 1), (True, 1), (1, 99999999)]:
            self.locator.update(start_line=start, end_line=end)
            self.assertRaises(ValueError, self.run_check)

    def test_mutable_or_wrong_commit(self):
        for revision in ("HEAD", self.rev["upstream_revision"][:8], "0" * 40):
            self.rev["upstream_revision"] = revision
            self.assertRaises((ValueError, subprocess.CalledProcessError), self.run_check)

    def test_wrong_reference_class(self):
        self.refs[0]["kind"] = "observation"
        self.assertRaises(ValueError, self.run_check)

    def test_paths_and_digest(self):
        self.rev["digest"] = "0" * 64
        self.assertRaisesRegex(ValueError, "digest mismatch", self.run_check)
        self.locator["path"] = "Cargo.toml"
        self.assertRaisesRegex(ValueError, "locator/source", self.run_check)
        for path in ("*", "../README.md", "/README.md", "not-a-file"):
            self.locator["path"] = self.location["path"] = path
            self.assertRaises(ValueError, self.run_check)

    def test_missing_repository(self):
        self.repo.clear()
        self.assertRaises(KeyError, self.run_check)


if __name__ == "__main__":
    unittest.main()
