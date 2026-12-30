"""Check full-pool scheduling and fixed mana values through the SA menu."""
import os
from random import Random
import unittest

import interaction_lab as lab
import lab_insight as insight


class TestInsight(unittest.TestCase):
    def test_every_name_once_per_cycle(self):
        scripts = dict.fromkeys((insight.SPELL, *insight.DRAINS, *insight.DOUBLERS,
                                 "Front", "Left // Right", "Land"), "ManaCost:no cost")
        for name in ("A", "B", "C", "D"):
            scripts[name] = f"Name:{name}\nTypes:Creature\nPT:1/1"
        n = len(scripts)
        boards = list(insight.plans(Random(71), 2*n + 3, scripts))
        self.assertEqual(len(lab.plan(boards, scripts)), 2 * (2*n + 3))
        for i in (0, n):
            self.assertCountEqual([b["cards"][0] for b in boards[i:i+n]], scripts.keys())
        self.assertEqual(boards[:3], list(insight.plans(Random(71), 3, scripts)))
        for b in boards:
            focus, _, left, right = b["cards"]
            self.assertEqual(len({focus, left, right}), 3)

    @unittest.skipUnless(os.environ.get("MTGB_COMBO_EXE"), "set MTGB_COMBO_EXE for real SA")
    def test_known_values_and_choice_evidence(self):
        # Check both the model and the engine against fixed printed values.
        values = {"Fire // Ice": 4, "Bottomless Pool // Locker Room": 6,
                  "Bala Ged Recovery": 3, "Beanstalk Giant": 7, "Delver of Secrets": 1,
                  "Walking Ballista": 0, "Forest": 0, "Reaper King": 10,
                  "Dismember": 3, "Reviving Vapors": 4}
        for seats in (2, 4):
            caster = seats - 1
            commands = [lab.request(dict(
                family="insight", cards=[name, insight.SPELL, "Grizzly Bears", "Aegis Turtle"],
                extras=["Epicure of Blood", "Boon Reflection"],
                params=dict(active=0, caster=3, pick=i % 3)), seats)
                for i, name in enumerate(values)]
            rows = list(lab.batch(os.environ["MTGB_COMBO_EXE"], commands, 60))
            for cmd, row, value in zip(commands, rows, values.values(), strict=True):
                with self.subTest(seats=seats, card=cmd["spec"]["cards"][0]):
                    self.assertEqual(row["status"], "pass", row)
                    self.assertEqual(row["actual"]["life"],
                                     [19 if value else 20] * caster + [20 + 2*value])
                    self.assertFalse(insight.complete(cmd, dict(row, paths=[["card:1"]])))
                    partial = dict(row["expected"], blocked=[])
                    self.assertFalse(insight.complete(cmd, dict(row, expected=partial)))


if __name__ == "__main__":
    unittest.main()
