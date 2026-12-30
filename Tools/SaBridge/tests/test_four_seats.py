"""Regression tests for the additional multiplayer gate, independent of effect receipts."""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import four_seats


class FourSeatTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.report = self.root / "four-seat-report.jsonl"

    def test_batch_forces_ordinary_cards_and_supplies_the_stack(self):
        scripts = {name: "K:Flying" for name in ("Plain", "Reply", "Absent", "Other")}
        scripts["Legacy"] = "ValidTgts$ Opponent"
        with (self.root / "new_cases.jsonl").open("w", encoding="utf8") as f:
            for name in ("Reply", "Legacy"):
                fixture = {"players": [{"hand": [name]}, {}]}
                f.write(json.dumps(dict(name=name, fixture=fixture, setup="response")) + "\n")
        plan = four_seats.prepare(self.root, self.root, {}, scripts,
                                  set(scripts) - {"Absent"}, {"Plain", "Reply", "Absent"})
        self.assertEqual(set(plan), {"Plain", "Reply", "Legacy"})
        self.assertEqual(plan["Plain"]["tags"], ["batch"])
        self.assertEqual(plan["Reply"]["stack_subject"], "Runeclaw Bear")
        self.assertNotIn("stack_subject", plan["Legacy"])

    def test_full_active_roster_and_reusable_setup(self):
        scripts = {
            "Foundational": "ValidTgts$ Opponent | Each opponent votes",
            "Historic": "K:Myriad",
            "WrongHand": "Defined$ Player.Opponent",
            "Unrelated": "K:Flying",
            "Inactive": "Each player",
        }
        fixture = {"players": [{"hand": ["Historic"]}, {}]}
        with (self.root / "old_cases.jsonl").open("w", encoding="utf8") as f:
            for name in ["Historic", "WrongHand", "Inactive"]:
                f.write(json.dumps(dict(name=name, fixture=fixture)) + "\n")
        self.report.write_text("stale", encoding="utf8")
        env = {}
        plan = four_seats.prepare(self.root, self.root, env, scripts, set(scripts) - {"Inactive"})
        self.assertEqual(set(plan), {"Foundational", "Historic", "WrongHand"})
        self.assertTrue({"target", "politics", "all"} <= set(plan["Foundational"]["tags"]))
        self.assertEqual(plan["Historic"]["source"], "old_cases")
        self.assertEqual(plan["Historic"]["fixture"], fixture)
        self.assertNotIn("fixture", plan["WrongHand"])
        self.assertFalse(self.report.exists())
        self.assertEqual(Path(env["MTGB_SA_FOUR_REPORT"]), self.report)
        lines = Path(env["MTGB_SA_FOUR_PLAN"]).read_text(encoding="utf8").splitlines()
        self.assertEqual([json.loads(line) for line in lines], list(plan.values()))

    def test_attack_control_and_board_wide_effects(self):
        scripts = {
            "Counter": "Types:Kindred Instant\nTargetType$ Spell | ValidTgts$ Creature | UnlessPayer$ TargetedController",
            "Combat": "T:Mode$ Attacks",
            "Clear": "A:SP$ DestroyAll | ValidCards$ Creature",
            "Steal": "A:SP$ GainControl | ValidTgts$ Creature.OppCtrl",
        }
        plan = four_seats.prepare(self.root, self.root, {}, scripts, set(scripts))
        self.assertEqual(plan["Counter"]["stack_subject"], "Memnite")
        self.assertIn("attack", plan["Combat"]["tags"])
        self.assertIn("global", plan["Clear"]["tags"])
        self.assertIn("control", plan["Steal"]["tags"])

    def test_requires_exact_roster_and_complete_results(self):
        plan = {"A": {}, "B": {}}
        a = dict(name="A", targets=11, menu=11, ticks=1, steps=3, after_exit=10)
        b = dict(name="B", targets=0, menu=0, ticks=2, steps=1, after_exit=0)

        def check(*rows):
            self.report.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf8")
            four_seats.verify(self.root, plan)

        check(b, a)
        for rows in [(a,), (a, a), (a, dict(b, name="C")), (a, b, a)]:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                check(*rows)
        for field, value in [("menu", 1), ("menu", 15), ("pending", True), ("ticks", 0),
                             ("panic", "panic"), ("menu_error", "unavailable"),
                             ("after_exit", 11), ("after_exit", 16), ("after_exit", None)]:
            with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                check(dict(a, **{field: value}), b)
        del a["steps"]
        with self.assertRaises(ValueError):
            check(a, b)

