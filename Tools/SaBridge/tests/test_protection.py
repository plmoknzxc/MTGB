from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


class ProtectionTests(unittest.TestCase):
    def test_match_exact_colours_and_complete_printed_line(self):
        script = ("Name:Trial\nManaCost:2 W\nTypes:Creature Knight\nPT:2/2\nK:First Strike\n"
                  "K:Protection from black\nK:Protection from red\n"
                  "Oracle:First strike, protection from black and from red")
        self.assertTrue(safe_family(script))
        for change in [
            script.replace("black", "blue", 1),
            script.replace("black", "red"),
            script.replace("red", "artifacts"),
            script.replace("K:First Strike", "K:Flash"),
            script.replace("K:Protection from red\n", ""),
            script.replace("Oracle:", "K:Flying\nOracle:"),
            script + r"\nDraw a card.",
        ]:
            with self.subTest(change=change):
                self.assertFalse(safe_family(change))

    def test_protection_requires_more_than_combat(self):
        for colour in ("white", "blue", "black", "red", "green", "each color"):
            row = dict(name="Trial", status="active", features=features("K:Protection from " + colour),
                       cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
            missing, = missing_mechanic_cases([row])
            self.assertEqual(missing["case"], "catalog_protection::colour_protection")
