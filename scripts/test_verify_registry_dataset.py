#!/usr/bin/env python3
"""Regression tests for exact candidate-to-Registry dataset verification."""

import pathlib
import tempfile
import unittest

from verify_registry_dataset import verify


class VerifyRegistryDatasetTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="icr-dataset-identity-")
        self.root = pathlib.Path(self.temp.name)
        self.candidate = self.root / "candidate"
        self.canonical = self.root / "canonical"
        for directory in (self.candidate, self.canonical):
            (directory / "nested").mkdir(parents=True)
            (directory / "manifest.json").write_bytes(b'{"schema_version":1}\n')
            (directory / "nested" / "evidence.json").write_bytes(b'{"sources":{}}\n')
        self.allowed = {"manifest.json", "nested/evidence.json"}

    def tearDown(self):
        self.temp.cleanup()

    def test_accepts_exact_canonical_file_set_and_bytes(self):
        verify(self.candidate, self.canonical, self.allowed)

    def test_rejects_byte_difference_even_when_semantic_data_could_match(self):
        (self.candidate / "manifest.json").write_bytes(b'{ "schema_version": 1 }\n')
        with self.assertRaisesRegex(ValueError, "differs from canonical Registry"):
            verify(self.candidate, self.canonical, self.allowed)

    def test_rejects_an_extra_candidate_file(self):
        (self.candidate / "untracked.json").write_text("{}\n")
        with self.assertRaisesRegex(ValueError, "file set differs from Git allowlist"):
            verify(self.candidate, self.canonical, self.allowed)

    def test_rejects_a_missing_canonical_file(self):
        (self.canonical / "nested" / "evidence.json").unlink()
        with self.assertRaisesRegex(ValueError, "canonical Registry file set differs"):
            verify(self.candidate, self.canonical, self.allowed)


if __name__ == "__main__":
    unittest.main()
