from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import HYBRID, safe_family
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Trial
ManaCost:2 RW G
Types:Creature Cat
PT:2/2
K:Double Strike
Oracle:Double strike"""


class HybridGuard(unittest.TestCase):
    def test_exact_two_color_symbols_and_remaining_rules(self):
        self.assertEqual(len(HYBRID), 10)
        for symbol in HYBRID:
            self.assertTrue(safe_family(SCRIPT.replace("RW", symbol)))
        for symbol in ("WR", "WW", "W/P", "WUG", "2W", "WG/U", "C/W", "RW X"):
            self.assertFalse(safe_family(SCRIPT.replace("RW", symbol)), symbol)
        self.assertFalse(safe_family(SCRIPT.replace("Double strike", "First strike")))
        self.assertFalse(safe_family(SCRIPT.replace("K:Double Strike", "K:Cascade")))

    def test_combat_does_not_prove_both_payment_options(self):
        row = dict(name="Trial", status="active", features=features(SCRIPT),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_hybrid::all_hybrid_payments_and_color_boundaries")
        self.assertNotIn("mana:hybrid", features(SCRIPT.replace("RW", "R W")))
