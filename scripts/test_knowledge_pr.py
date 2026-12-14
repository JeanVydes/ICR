"""Gate policy tests. Real integration and digest verification stay in the ICR CLI."""

import unittest
from unittest.mock import patch

import knowledge_pr as gate

BASE = "a" * 40
STAGE = "b" * 40
SIMPLE = gate.SIMPLE + "single.json"
STRUCT, SEMANTIC, REVIEW = (
    gate.CAMPAIGN + "example/" + name
    for name in ("proposal.json", "semantic-proposal.json", "review.json")
)
BUNDLE = {STRUCT, SEMANTIC, REVIEW}


class Gate(unittest.TestCase):
    def setUp(self):
        self.changes = {(BASE, "HEAD"): BUNDLE, (BASE, STAGE): {STRUCT},
                        (STAGE, "HEAD"): {SEMANTIC, REVIEW}}
        self.registry = {"registry/manifest.json"}
        self.prior = set()
        self.docs = {STRUCT: {"base": BASE, "id": "structure"},
                     SEMANTIC: {"base": STAGE, "id": "semantic"}, REVIEW: {},
                     SIMPLE: {"base": BASE, "id": "simple"}}
        self.start("changes", side_effect=lambda a, b: self.changes[a, b])
        self.start("paths", side_effect=lambda *args: self.registry if args[0] == "diff" else self.prior)
        self.start("read", side_effect=lambda rev, path: self.docs[path])
        self.parents = self.start("git", return_value=f"{STAGE} {BASE}\n".encode())
        self.ancestor = self.start("subprocess.call", return_value=0)

    def start(self, target, **kwargs):
        mock = patch("knowledge_pr." + target, **kwargs)
        self.addCleanup(mock.stop)
        return mock.start()

    def test_valid_layouts_and_noop(self):
        self.assertEqual(gate.select(BASE), (STRUCT, STAGE, SEMANTIC, REVIEW))
        self.changes[BASE, "HEAD"] = {SIMPLE}
        self.assertEqual(gate.select(BASE), (SIMPLE,))
        self.changes[BASE, "HEAD"] = set()
        self.registry.clear()
        self.assertEqual(gate.select(BASE), ())

    def test_incomplete_mixed_or_unpaired(self):
        for files in [set(), BUNDLE - {REVIEW}, BUNDLE | {SIMPLE}, {SIMPLE, SIMPLE + ".json"},
                      {STRUCT, SEMANTIC, REVIEW.replace("example", "other")}]:
            with self.subTest(files=files), self.assertRaises(ValueError):
                self.changes[BASE, "HEAD"] = files
                gate.select(BASE)
        self.registry.clear()
        self.changes[BASE, "HEAD"] = BUNDLE
        self.assertRaises(ValueError, gate.select, BASE)

    def test_stale_base_or_unrelated_stage(self):
        self.docs[STRUCT]["base"] = "c" * 40
        self.assertRaises(ValueError, gate.select, BASE)
        self.docs[STRUCT]["base"] = BASE
        self.ancestor.return_value = 1
        self.assertRaises(ValueError, gate.select, BASE)
        self.ancestor.return_value = 0
        self.parents.return_value = f"{STAGE} {BASE} {BASE}".encode()
        self.assertRaises(ValueError, gate.select, BASE)

    def test_immutable_history_and_ids(self):
        self.prior.add(STRUCT)
        self.assertRaises(ValueError, gate.select, BASE)
        self.prior.clear()
        self.prior.add(SIMPLE)
        self.docs[SEMANTIC]["id"] = "simple"
        self.assertRaises(ValueError, gate.select, BASE)
        self.docs[SEMANTIC]["id"] = "structure"
        self.assertRaises(ValueError, gate.select, BASE)

    def test_reviewed_stage_alias_is_supported_without_aliasing_identity(self):
        alternate = STRUCT.replace("/proposal.json", "/structure-proposal.json")
        self.changes[BASE, "HEAD"] = {alternate, SEMANTIC, REVIEW}
        self.changes[BASE, STAGE] = {alternate}
        self.docs[alternate] = self.docs[STRUCT]
        self.assertEqual(gate.select(BASE), (alternate, STAGE, SEMANTIC, REVIEW))
        self.changes[BASE, "HEAD"].add(STRUCT)
        self.assertRaises(ValueError, gate.select, BASE)
        self.changes[BASE, "HEAD"].remove(STRUCT)
        prior = alternate.replace("/example/", "/prior/")
        self.prior.add(prior)
        self.docs[prior] = self.docs[alternate]
        self.assertRaises(ValueError, gate.select, BASE)

    def test_stage_cannot_be_edited_afterwards(self):
        self.changes[STAGE, "HEAD"] = BUNDLE
        self.assertRaises(ValueError, gate.select, BASE)

    def test_report_consistency_is_not_acceptance(self):
        gate.check_report({"report_outcome": {"outcome": "accepted"}, "blocking": 0})
        for outcome, blocking in [("inconclusive", 0), ("changes_requested", 0), ("accepted", 1)]:
            with self.subTest(outcome=outcome), self.assertRaises(ValueError):
                gate.check_report({"report_outcome": {"outcome": outcome}, "blocking": blocking})


if __name__ == "__main__":
    unittest.main()
