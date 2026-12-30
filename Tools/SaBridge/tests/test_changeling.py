from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = r"""Name:Trial
ManaCost:2 GU
Types:Creature Shapeshifter
PT:2/2
K:Changeling
K:Reach
Oracle:Changeling (This card is every creature type.)\nReach"""


class ChangelingGuard(unittest.TestCase):
    def test_reject_unverified_trigger_or_inconsistent_rules(self):
        self.assertTrue(safe_family(SCRIPT))
        self.assertFalse(safe_family(SCRIPT.replace("every creature type", "a Dragon")))
        self.assertFalse(safe_family(SCRIPT.replace("K:Reach", "K:Champion:Creature")))
        self.assertFalse(safe_family(SCRIPT.replace("K:Reach", "K:Flying")))

    def test_hybrid_and_type_checks_are_both_required(self):
        row = dict(name="Trial", status="active", features=features(SCRIPT),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing = {m["case"] for m in missing_mechanic_cases([row])}
        self.assertEqual(missing, {"catalog_changeling::creature_types_across_zones_and_controllers",
                                   "catalog_hybrid::all_hybrid_payments_and_color_boundaries"})
