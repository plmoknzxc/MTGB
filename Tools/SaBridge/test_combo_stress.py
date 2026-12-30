"""Negative controls for pair coverage, scope attribution and failure replay."""
import csv
import json
from pathlib import Path
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

import ai_stress


def case(seats, family, roles, **extra):
    return dict(key=f"{seats}|{family}|{roles}", family=family, seats=seats,
                status="pass", stage="checked", paths=[], **extra)


class CombinationReportTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.out = Path(temp.name)

    def report(self, rows, names=("A", "B")):
        return ai_stress.combination_report(iter(rows), names, self.out)

    def test_protocol_sampling_keeps_previous_and_new_failures(self):
        todo = [(f"cube-{i}", "cube", {}) for i in range(1, 7)]
        for key, mode, _ in todo:
            path = self.out / key
            path.mkdir()
            data = dict(mode=mode, status="ended", menu_error="bad menu" if key == "cube-2" else None)
            (path / "result.json").write_text(json.dumps(data))
            (path / "start.json").write_text("{}")
        (self.out / "protocol").mkdir()
        (self.out / "protocol/results.json").write_text(json.dumps({"cube-4": {"status": "failed"}}))
        sampled = ai_stress.protocol_cases(todo, [{"key": "cube-3"}], 1, self.out)
        self.assertEqual(list(sampled), ["cube-1", "cube-2", "cube-3", "cube-4"])
        opts = SimpleNamespace(replay=self.out, mode=None, all=False, protocol_rounds=1)
        self.assertEqual(list(ai_stress.inputs(opts)), [todo[1], todo[3]])

    def test_equal_totals_with_different_roles_do_not_pair(self):
        with self.assertRaisesRegex(RuntimeError, "missing two or four"):
            self.report([case(2, "combat", "A|B"), case(4, "combat", "B|A")])

    def test_bad_or_unfinished_row(self):
        row = case(2, "combat", "A|B")
        for bad in [dict(row, seats=4), dict(row, family="death"), dict(row, stage="setup")]:
            with self.subTest(row=bad), self.assertRaises(RuntimeError):
                self.report([bad, case(4, "combat", "A|B")])
        with self.assertRaisesRegex(RuntimeError, "duplicate"):
            self.report([row, row, case(4, "combat", "A|B")])

    def test_hand_role_cannot_promote_a_card_to_resolution_coverage(self):
        rows = []
        for seats in (2, 4):
            rows.extend([case(seats, "hand-value", "A|A|B|C", inspected=3),
                         case(seats, "stack-exile", "A|B"),
                         case(seats, "zone-bounce", "A|true")])
        report = self.report(rows, ("A", "B", "C"))
        self.assertEqual(report["pairs"], 3)
        self.assertEqual(report["hand"]["both_seats"], 3)
        with (self.out / "combination-coverage.csv").open(encoding="utf-8-sig") as f:
            scopes = {r["script"]: r["scope"] for r in csv.DictReader(f)}
        self.assertEqual(scopes, {"A":"other-interactions", "B":"stack-or-stack-and-hand", "C":"hand-only"})
        with self.assertRaisesRegex(RuntimeError, "not every script"):
            self.report(rows, ("A", "B", "C", "D"))

    def test_failed_run_retries_only_the_failure_and_retains_it_on_success(self):
        both = [case(seats, "combat", "A|B") for seats in (2, 4)]
        failure = dict(both[1], status="failure", stage="damage", error="unexpected")
        def simulate(cmd, *, stdout, **kwargs):
            if len(cmd) == 1:
                rows = [both[0], failure]
            else:
                self.assertEqual(cmd[1:], ["--replay-failures", self.out / "combinations.jsonl"])
                rows = [both[1]]
            for row in rows:
                stdout.write((json.dumps(row) + "\n").encode())
            return SimpleNamespace(returncode=int(len(cmd)==1))
        with patch.object(ai_stress.subprocess, "check_output", return_value=b'["A","B"]'), \
                patch.object(ai_stress.subprocess, "run", side_effect=simulate):
            report = ai_stress.combinations(Path(__file__), self.out, 10)
        self.assertEqual((report["failed"], report["reproduced"]), (1, 0))
        self.assertIn("unexpected", (self.out / "combinations.jsonl").read_text())


if __name__ == "__main__":
    unittest.main()

