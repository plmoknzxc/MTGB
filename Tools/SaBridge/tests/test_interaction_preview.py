from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bulk_preview as bulk
import interaction_preview as preview
from run_interaction_preview import encode, grade, sha


class InteractionEvidence(unittest.TestCase):
    def test_separate_activation_requires_own_evidence(self):
        with patch.object(bulk.matrix, "proposals", return_value=[("event", "", ({}, {}))]):
            paths, gaps = bulk.matrix_status("Name:Demo\nT:Mode$ ChangesZone\nA:AB$ Draw")
        self.assertTrue(paths)
        self.assertIn("触发场景未验证独立启动异能", gaps)

    def test_no_omitted_or_duplicate_plans(self):
        row = dict(name="Demo", paths=["one"])
        for plans in ([], [row, row], [row, dict(name="Other", paths=[])]):
            with self.assertRaises(ValueError):
                preview.selected(plans)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.rows = [dict(id=k, actual=True, menu=True) for k in ("mode", "cost", "trigger")]
        (self.folder / "inputs.json").write_bytes(encode(dict(names=["A", "B"])))
        (self.folder / "requests.jsonl").write_bytes(b"\n".join(encode(dict(id=r["id"])) for r in self.rows))
        (self.folder / "expected.json").write_bytes(encode(
            {r["id"]: [True, "B" if r["id"] == "trigger" else "A"] for r in self.rows}))
        self.save("win", self.rows)
        self.save("linux", self.rows)

    def save(self, system, rows):
        raw = b"\n".join(map(encode, rows))
        (self.folder / f"{system}.jsonl").write_bytes(raw)
        (self.folder / f"{system}-receipt.json").write_bytes(
            encode(dict(system=system, stamp="current", result=sha(raw))))

    def test_failed_sibling_excludes_entire_name(self):
        self.assertEqual(grade(self.folder, "current")["passed"], ["A", "B"])
        self.rows[1]["actual"] = False
        self.save("linux", self.rows)
        result = grade(self.folder, "current")
        self.assertEqual(result["passed"], ["B"])
        self.assertIn("cost", result["failed"]["A"]["linux"])

    def test_stale_or_modified_results(self):
        with self.assertRaises(ValueError):
            grade(self.folder, "old")
        (self.folder / "win.jsonl").write_bytes(b"")
        with self.assertRaises(ValueError):
            grade(self.folder, "current")

    def test_missing_reordered_and_direct_submission_rejected(self):
        for rows in (self.rows[:-1], self.rows[::-1], [dict(r, menu=False) for r in self.rows]):
            self.save("linux", rows)
            with self.assertRaises(ValueError):
                grade(self.folder, "current")
