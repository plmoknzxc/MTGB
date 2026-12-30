"""Negative controls for the two-table effect ledger. No engine build required."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import paired


class PairChecks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.out = Path(tmp.name)
        self.row = dict(name="Test", zh="测试", kind="Plane", index=1, printings=["A/1"],
                        sha256=hashlib.sha256(b"original").hexdigest())
        self.logs = [dict(name="Test", kind="Plane", key="A/1", seats=n, observed=True,
                          effect=n == 2, passed=True) for n in (2, 4)]
        self.results = [dict(self.row, passed=True, seats=n, tables=1) for n in (2, 4)]

    def history(self, rows):
        log = self.out/"effective.jsonl"
        log.write_text("".join(json.dumps(r)+"\n" for r in rows), encoding="utf8")
        summary = self.out/"summary.json"
        paired.emit(summary, dict(effectiveLog=log.name, effectiveSha256=paired.sha(log),
                                  totals=dict(names=1, effect=0)))
        return summary

    def test_one_missing_effect_requires_both_tables(self):
        p = self.history(self.logs)
        self.assertEqual(paired.missing_effects(p, [self.row]), {"Test"})
        (self.out/"effective.jsonl").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "digest"):
            paired.missing_effects(p, [self.row])

    def test_invalid_baseline(self):
        a, b = self.logs
        for rows in ([a], [a, a], [a, dict(b, key="B/2")], [a, dict(b, observed=False)],
                     [a, dict(b, passed=False)], [a, dict(b, effect=True)]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                paired.missing_effects(self.history(rows), [self.row])

    def test_script_changed_without_digest_update(self):
        path = self.out/"materials"
        for script in ("original", "modified"):
            path.write_text(json.dumps(dict(self.row, script=script)), encoding="utf8")
            if script == "original":
                paired.verify_materials(path, [self.row])
            else:
                with self.assertRaisesRegex(ValueError, "stale material"):
                    paired.verify_materials(path, [self.row])

    def test_no_false_pairs(self):
        a, b = self.results
        for change in (dict(seats=2), dict(tables=0), dict(sha256="other"), dict(error="panic"),
                       dict(kind="Scheme"), dict(index=2), dict(name="Other")):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as d:
                with self.assertRaises(ValueError):
                    paired.summarize([self.row], [a, dict(b, **change)], Path(d))
        with self.assertRaises(ValueError):
            paired.summarize([self.row], [a], self.out)

    def test_failed_table_does_not_count_as_pair(self):
        self.results[1].update(passed=False, error="failed")
        self.assertFalse(paired.summarize([self.row], self.results, self.out))


if __name__ == "__main__":
    unittest.main()
