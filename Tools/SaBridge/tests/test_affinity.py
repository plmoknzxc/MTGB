from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = r"""Name:Trial
ManaCost:5 U
Types:Creature Drone
PT:3/2
K:Affinity:Artifact
K:Flying
Oracle:Affinity for artifacts\nFlying"""


class AffinityGuard(unittest.TestCase):
    def test_match_selector_and_remaining_rules(self):
        self.assertTrue(safe_family(SCRIPT))
        for old, new in (("Affinity:Artifact", "Affinity:Equipment"), ("Artifact", "Artifact:lands"),
                         ("Artifact", "Artifact:"), ("Artifact", "Artifact.OppCtrl"),
                         ("K:Flying", "K:Affinity:Artifact\nK:Flying"),
                         ("K:Flying", "K:Cascade\nK:Flying"), ("\\nFlying", "\\nTrample")):
            with self.subTest(change=new):
                self.assertFalse(safe_family(SCRIPT.replace(old, new)))

    def test_combat_alone_does_not_prove_discount(self):
        row = dict(name="Trial", status="active", features=features(SCRIPT),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_affinity::count_only_matching_permanents_and_preserve_colors")
