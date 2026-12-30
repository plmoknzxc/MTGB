from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


PLAIN = """Name:Trial
ManaCost:W
Types:Legendary Creature Dog
PT:2/2"""


class LegendGuard(unittest.TestCase):
    def test_only_printed_keywords(self):
        self.assertTrue(safe_family(PLAIN))
        self.assertTrue(safe_family(PLAIN + "\nK:Flying\nK:Vigilance\nOracle:Flying, vigilance"))
        for suffix in ("K:Flying", "K:Flying\nOracle:Reach", "Oracle:Reach",
                       "K:Vigilance\nK:Vigilance\nOracle:Vigilance, vigilance",
                       "K:Flying\nOracle:Flying\nALTERNATE", "K:Partner\nOracle:Partner"):
            with self.subTest(suffix=suffix):
                self.assertFalse(safe_family(PLAIN + "\n" + suffix))

    def test_combat_does_not_verify_legend_rule(self):
        row = dict(name="Trial", status="active", features=features(PLAIN),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_legend::keep_one_same_name_per_controller")
        self.assertNotIn("effect:LegendaryCreature", features("Types:Legendary Artifact"))
