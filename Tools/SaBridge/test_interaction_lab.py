"""Python checks plus an opt-in end-to-end negative control with an SA binary."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

import interaction_lab as lab
from lab_coverage import labels, matrix


def spec(extras=()):
    return dict(family="combat", cards=["a", "b"], extras=list(extras), params={})


def result(cmd, delta=0):
    return dict(**cmd, family="combat", status="mismatch" if delta else "pass",
                stage="combat outcome", paths=[["attack:1:player:2"], ["ok"]],
                expected={"life": [20, 19], "objects": ["ok", "ok"], "blocks": []},
                actual={"life": [20, 19 + delta], "objects": ["ok", "ok"], "blocks": []})


class TestLab(unittest.TestCase):
    def test_plan_identity_and_replay(self):
        board = spec()
        cases = lab.plan([board], {"a", "b"})
        self.assertEqual({k[1] for k in cases}, {2, 4})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            lab.plan([board, board], {"a", "b"})
        with tempfile.TemporaryDirectory() as tmp:
            args = SimpleNamespace(replay=Path(tmp)/"input")
            lab.write_rows(args.replay, cases.values())
            self.assertEqual(list(lab.generate(args, {})), [board])
            args.replay.write_text(lab.encode(dict(lab.request(board, 4), key="old")), encoding="utf8")
            with self.assertRaisesRegex(ValueError, "changed"):
                list(lab.generate(args, {}))

    def test_corrupt_or_partial_receipts_are_rejected(self):
        cmd = lab.request(spec(), 2)
        row = result(cmd)
        self.assertEqual(lab.receipt(cmd, row), row)
        for change in (dict(seats=4), dict(key="old"), dict(stage="setup"), dict(paths=[]),
                       dict(expected=[{}], actual=[{}]), dict(status="mismatch"),
                       dict(actual=result(cmd, 1)["actual"])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                lab.receipt(cmd, dict(row, **change))

    def test_worker_dies_mid_line(self):
        calls = [lab.request(dict(spec(), params={"case": i}), 2) for i in range(3)]
        first = lab.encode(result(calls[0])).encode() + b"\n{"
        last = lab.encode(result(calls[2])).encode() + b"\n"
        for stop, status in ((subprocess.CompletedProcess([], 11, first), "crash"),
                             (subprocess.TimeoutExpired([], 1, output=first), "timeout")):
            with patch.object(subprocess, "run", side_effect=[stop, subprocess.CompletedProcess([], 0, last)]):
                rows = list(lab.batch("fake", calls, 1))
                self.assertEqual([r["status"] for r in rows], ["pass", status, "pass"])
                self.assertEqual([r["key"] for r in rows], [c["key"] for c in calls])

    def test_each_failure_shrinks_without_switching_symptoms(self):
        def play(cmd):
            return result(cmd, 1 if "needed" in cmd["spec"]["extras"] else -1)
        original = [play(lab.request(spec([c, "needed", "unused"]), 2)) for c in ("A", "B")]
        with tempfile.TemporaryDirectory() as tmp:
            stats = lab.investigate(original, play, Path(tmp))
            self.assertEqual(stats, dict(reproduced=2, signatures=1, confirmed=2))
            minimal = list(map(json.loads, (Path(tmp)/"minimized.jsonl").read_bytes().splitlines()))
            self.assertEqual({r["original"] for r in minimal}, {r["key"] for r in original})
            self.assertTrue(all(r["spec"]["extras"] == ["needed"] for r in minimal))

    def test_intermittent_failure_keeps_the_first_receipt(self):
        failed = result(lab.request(spec(), 2), 1)
        with tempfile.TemporaryDirectory() as tmp:
            stats = lab.investigate([failed], result, Path(tmp))
            self.assertEqual(stats, dict(reproduced=0, signatures=0, confirmed=0))
            self.assertEqual(failed["status"], "mismatch")
            self.assertFalse(json.loads((Path(tmp)/"replay.jsonl").read_bytes())["reproduced"])

    def test_two_different_participants_and_both_sizes_required(self):
        tags = {"a": ["A", "B"], "b": ["C"]}
        cases = lab.plan([spec()], tags)
        rows = {k: result(cmd) for k, cmd in cases.items()}
        self.assertEqual(matrix(tags, rows)[3], {("A", "C"): 1, ("B", "C"): 1})
        next(r for r in rows.values() if r["seats"] == 4)["status"] = "panic"
        self.assertFalse(matrix(tags, rows)[3])
        self.assertNotIn("抓牌", labels("Oracle:Draw\nA:SP$ Pump | SpellDescription$ Draw or Exile"))
        self.assertIn("抓牌", labels("A:SP$ Draw | SpellDescription$ Open a window"))

    @unittest.skipUnless(os.environ.get("MTGB_COMBO_EXE"), "set MTGB_COMBO_EXE for real SA")
    def test_missing_death_trigger_is_detected_and_minimized(self):
        exe = Path(os.environ["MTGB_COMBO_EXE"]).resolve(strict=True)
        # Supply a vanilla body in the mandatory drain role. Never edit the database.
        board = dict(family="chain", cards=["Raise the Alarm", "Skulltap", "Fumigate",
                     "Cruel Celebrant", "Vindictive Vampire", "Glory Seeker"],
                     extras=["Mirkwood Bats", "Essence Warden", "Cylian Elf"], params={"last": True})
        def play(cmd):
            row, = lab.batch(exe, [cmd], 60)
            return row
        for seats in (2, 4):
            self.assertEqual(play(lab.request(board, seats))["status"], "pass")
            wrong = dict(board, cards=board["cards"].copy())
            wrong["cards"][3] = "Runeclaw Bear"
            bad = play(lab.request(wrong, seats))
            self.assertEqual(bad["status"], "mismatch")
            self.assertEqual(play(lab.request(wrong, seats)), bad)
            reduced = lab.reduce_board(bad, play, lambda _: None)
            self.assertFalse(reduced["spec"]["extras"])
            self.assertEqual(reduced["expected"]["sacrificed"], [21] + [19]*(seats-1))
            self.assertEqual(reduced["actual"]["sacrificed"], [20]*seats)
            self.assertEqual(play(lab.request(reduced["spec"], seats)), reduced)


if __name__ == "__main__":
    unittest.main()
