"""Coverage gates for the paired hand sweep, independent of Rust compilation."""
import csv
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import hand_sweep as sweep
import hand_extra


def sample(size=2):
    state = dict(life=[20] * size, stack=0, battlefield=0, terminal=False,
                 library=[15] * size, hand=[1] * size, graveyard=[0] * size)
    row = dict(name="A", seats=size, actor=size-1, action="cast", ticks=2, steps=0,
               before=state, after=dict(state, battlefield=1), targets=0,
               after_exit=0, menu=0, effect_asserted=False)
    plan = dict(name="A", seats=size, expect_suspend=False)
    return plan, row


class HandSweep(unittest.TestCase):
    def test_fixed_backlog(self):
        self.assertEqual(len(sweep.roster()), 12787)

    def test_scripts_use_canonical_printing_not_token_or_half(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "catalog"
            path.write_text('token: { script: "Name:Token" }, name: "A // B", zh: "", '
                            'script: "Name:A"\n', encoding="utf8")
            self.assertEqual(sweep.indexed_scripts(path, {"A // B"}), {"A // B": "Name:A"})
            with self.assertRaises(ValueError):
                sweep.indexed_scripts(path, {"Token"})

    def test_no_duplicate_or_foreign_receipts(self):
        plan, row = sample()
        for reports in ([row, row], [dict(row, name="B")]):
            with self.assertRaises(ValueError):
                sweep.assess([plan], reports)
        self.assertIn("A", sweep.assess([plan], [])[1])

    def test_empty_stack_and_correct_front_action_required(self):
        plan, row = sample()
        self.assertIsNone(sweep.issue(row, plan))
        strict = dict(plan, expect_effect=True)
        self.assertTrue(sweep.issue(row, strict))
        self.assertIsNone(sweep.issue(dict(row, effect_asserted=True), strict))
        for changes in ({"action": "land"}, {"action": "suspend"}, {"ticks": 0},
                        {"after": None}, {"after": dict(row["after"], stack=1)},
                        {"seats": 4}, {"actor": 2}, {"targets": 4, "menu": 4},
                        {"targets": 2, "menu": 0}, {"menu_error": "dialog"},
                        {"pending": "setup"}, {"panic": "boom"}):
            self.assertTrue(sweep.issue(dict(row, **changes), plan), changes)
        self.assertIsNone(sweep.issue(dict(row, action="suspend"), dict(plan, expect_suspend=True)))

    def test_after_exit_requires_original_ids(self):
        plan, row = sample(4)
        ok = dict(row, menu=11, targets=11, after_exit=10)
        self.assertIsNone(sweep.issue(ok, plan))
        self.assertTrue(sweep.issue(dict(ok, after_exit=11), plan))
        self.assertTrue(sweep.issue(dict(ok, menu=10, targets=10), plan))

    def test_passing_retry_does_not_override_first_failure(self):
        plan, row = sample()
        base = [plan, dict(plan, name="B")]
        with patch.object(sweep, "run_once", side_effect=[
            ({"A": row}, {"B": "missing receipt"}, {}),
            ({"B": dict(row, name="B")}, {}, {}),
        ]) as run:
            stats, errors = sweep.paired_job(None, Path("."), base, 2, 30)
        self.assertEqual(run.call_args_list[1].args[2], [base[1]])
        self.assertEqual(stats["passed"], 1)
        self.assertEqual(errors, [dict(name="B", seats=2, error="missing receipt", retry=None)])

    def test_csv_requires_same_two_seat_and_four_seat_rosters_and_current_hashes(self):
        with tempfile.TemporaryDirectory() as scratch:
            out = Path(scratch)
            summary = dict(names=1, paired=1, namedSuite=None, tables={})
            for count in (2, 4):
                plan, result = sample(count)
                folder = out / str(count)
                folder.mkdir()
                sweep.emit(folder / "plan.jsonl", [dict(plan, baseline_extra=True)])
                sweep.emit(folder / "report.jsonl", [result])
                summary["tables"][str(count)] = dict(
                    exit=0, planSHA256=sweep.sha(folder / "plan.jsonl"),
                    reportSHA256=sweep.sha(folder / "report.jsonl"))
            sweep.write_coverage(out, summary)
            with (out / "paired.csv").open(encoding="utf-8-sig", newline="") as f:
                self.assertEqual(list(csv.reader(f))[1][:4], ["A", "补充局面", "施放", "施放"])
            (out / "4/report.jsonl").write_text("", encoding="utf8")
            with self.assertRaisesRegex(ValueError, "stale"):
                sweep.write_coverage(out, summary)

    def test_named_proof_only_credited_to_passing_suite(self):
        text = "test actual ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n"
        log = "MTGB_CASE\tactual\tA\n"
        evidence = hand_extra.collect(text, log, ["A", "B"])
        self.assertEqual(evidence["missing"], ["B"])
        for stdout, stderr in ((text, log.replace("actual", "not_run")), ("", log)):
            with self.assertRaises(ValueError):
                hand_extra.collect(stdout, stderr, ["A"])


if __name__ == "__main__":
    unittest.main()
