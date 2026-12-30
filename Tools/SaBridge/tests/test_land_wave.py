from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import land_wave
from migration import LAND_EFFECT_CASES, TARGET_ACTIVATION, missing_mechanic_cases


class LandWaveTests(unittest.TestCase):
    def test_only_approved_scripts(self):
        self.assertEqual(len(land_wave.CASES), 36)
        for name in land_wave.CASES:
            with self.subTest(name=name):
                self.assertIsNone(land_wave.profile(f"Name:{name}\nManaCost:no cost\nTypes:Land"))
        self.assertEqual(land_wave.CASES["Command Tower"][2], "Tower")
        for name in ("Paliano, the High City", "Cryptic Spires"):
            self.assertNotIn(name, land_wave.CASES)

    def test_dedicated_effect_evidence_is_card_specific(self):
        for tag, names in LAND_EFFECT_CASES.items():
            for name in names:
                with self.subTest(tag=tag,name=name):
                    row = dict(name=name, features=[tag], cases=[TARGET_ACTIVATION], status="active")
                    self.assertIn(name, land_wave.CASES)
                    self.assertEqual(list(missing_mechanic_cases([row])), [])
                    for changed in (dict(row, cases=[]), dict(row, name="Other Land")):
                        self.assertTrue(list(missing_mechanic_cases([changed])))
                    other = dict(row, features=[tag, "A:AB:Unknown"])
                    self.assertEqual([case["features"] for case in missing_mechanic_cases([other])],
                                     [["A:AB:Unknown"]])
