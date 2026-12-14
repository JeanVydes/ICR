import hashlib
from pathlib import Path
import tempfile
import unittest

from verify_source_captures import unique, verify


class Captures(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.file = self.root / "body.md"
        self.index = {"r": {"file": "body.md", "url": "u", "effective_url": "v"}}
        self.rev = {"source": "s", "effective_url": "v"}
        self.evidence = {"sources": {"s": {"location": {"url": "u"}}},
                         "revisions": {"r": self.rev}}
        ref = {"kind": "source", "revision": "r",
               "locator": {"kind": "section", "heading": "## Title"}}
        self.proposal = {"changes": [{"mutation": {"evidence": [ref, ref]}}]}
        self.capture(b"~~~text\r\n## Title\r\n~~~\r\n## Title\r\n")

    def capture(self, data):
        self.file.write_bytes(data)
        self.rev["digest"] = hashlib.sha256(data).hexdigest()

    def check(self):
        return verify(self.root, self.evidence, self.proposal, self.index)

    def test_repeated_reference_unique_heading(self):
        self.assertEqual(self.check(), [("r", 4, "## Title")] * 2)

    def test_missing(self):
        self.file.unlink()
        with self.assertRaises(FileNotFoundError):
            self.check()

    def test_mutation(self):
        self.file.write_bytes(b"## Title\n")
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            self.check()

    def test_missing_and_duplicate_heading(self):
        for count in (0, 2):
            self.capture(b"## Title\n" * count)
            with self.assertRaisesRegex(ValueError, f"{count} matches"):
                self.check()

    def test_duplicate_index_key(self):
        with self.assertRaises(ValueError):
            unique([("r", {}), ("r", {})])

    def test_url(self):
        self.index["r"]["effective_url"] = "u"
        with self.assertRaisesRegex(ValueError, "URL mismatch"):
            self.check()

    def test_escape(self):
        (self.root / "alias").symlink_to(self.file)
        (self.root / "dir").symlink_to(self.root)
        for name in ("alias", "dir/body.md", "../body.md", str(self.file)):
            self.index["r"]["file"] = name
            with self.assertRaises((ValueError, OSError)):
                self.check()


if __name__ == "__main__":
    unittest.main()
