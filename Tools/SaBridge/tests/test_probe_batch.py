from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import self_regeneration, pump_family
from migration import digest, features, missing_mechanic_cases
from probe_batch import trials, classify, compare


SCRIPT = """Name:Trial
ManaCost:2 W B
Types:Creature Skeleton
PT:1/2
A:AB$ Regenerate | Cost$ B | Defined$ Self | SpellDescription$ Regenerate this creature.
Oracle:{B}: Regenerate this creature."""


class BatchTests(unittest.TestCase):
    def test_regeneration_shape(self):
        self.assertEqual(self_regeneration(SCRIPT), ("Regenerate", "B", 0, "Self"))
        for old, new in (("Cost$ B", "Cost$ G"), ("Defined$ Self", "Defined$ Targeted"),
                         ("Cost$ B", "Cost$ B | ActivationLimit$ 1"), ("{B}", "{3}"),
                         ("PT:1/2", "PT:1/2\nK:Flash"), ("{B}", r"Haste\n{B}"),
                         ("PT:1/2", "PT:1/2\nSVar:Extra:DB$ Draw")):
            self.assertIsNone(self_regeneration(SCRIPT.replace(old, new)))

    def test_unsigned_stat_and_cost(self):
        text = """Name:Trial
ManaCost:2 W
Types:Creature Human
PT:1/3
A:AB$ Pump | Cost$ W T | Defined$ Self | NumDef$ 3 | SpellDescription$ This creature gets +0/+3 until end of turn.
Oracle:{W}, {T}: This creature gets +0/+3 until end of turn."""
        self.assertEqual(pump_family(text)[2:4], ([0, 3], "{W}, {T}"))
        self.assertIsNone(pump_family(text.replace("NumDef$ 3", "NumDef$ -3")))
        self.assertIsNone(pump_family(text.replace(", {T}", "")))

    def test_no_activation_credit_for_cast_or_other_regeneration(self):
        card = dict(name="Trial", status="active", features=features(SCRIPT),
                    cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion",
                           "catalog_activated::jar_replaces_one_destruction_including_lethal_damage_but_not_exile"])
        missing, = missing_mechanic_cases([card])
        self.assertEqual(missing["case"], "catalog_batch::self_regeneration")

    def test_trial_identity(self):
        card = dict(name="Trial", status="candidate", script_sha256=digest(SCRIPT.encode()))
        scripts = {"Trial": [SCRIPT]}
        batch = trials([card, dict(card, status="active")], scripts)
        self.assertEqual(batch["Trial"]["lands"], ["Forest", "Forest", "Plains", "Swamp"])
        self.assertEqual(batch["Trial"]["pt"], [1, 2])
        with self.assertRaises(ValueError):
            trials([card], {"Trial": [SCRIPT + " "]})
        result = dict(name="Trial", result="cast_only")
        for rows in ([], [result, result], [dict(result, name="Another")]):
            with self.assertRaises(ValueError):
                classify(batch, rows)
        self.assertEqual(classify(batch, [result]), {"Trial": "cast_only"})

    def test_trial_alone_cannot_count_as_verified(self):
        card = dict(name="Trial", status="candidate", script_sha256="abc", prints={}, zh="测试")
        active = dict(card, status="active", cases=["effect"])
        ok = {"Trial": "cast_only"}
        self.assertEqual(list(compare([card], [card], ok)), [])
        self.assertEqual(len(list(compare([card], [active], ok))), 1)
        for row, results in ((active, {"Trial": "entry_decision"}),
                             (dict(active, cases=[]), ok), (dict(active, script_sha256="xyz"), ok)):
            with self.assertRaises(ValueError):
                list(compare([card], [row], results))
