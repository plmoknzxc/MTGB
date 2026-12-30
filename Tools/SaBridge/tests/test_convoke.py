from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import TAP_TO_PAY, safe_family, tap_payment_base
from migration import features, missing_mechanic_cases


class AssistedPaymentTests(unittest.TestCase):
    def test_keyword_and_effect_must_both_match(self):
        for tag, reminder in TAP_TO_PAY.items():
            script = f"Name:Trial\nManaCost:5\nTypes:Artifact Creature Golem\nPT:3/3\nK:{tag}\nOracle:{reminder}"
            self.assertTrue(safe_family(tap_payment_base(script)))
            for change in [
                script.replace("ManaCost:5", "ManaCost:X"),
                script.replace("Oracle:", "K:Flashback\nOracle:"),
                script.replace("Oracle:", f"K:{tag}\nOracle:"),
                script.replace("Oracle:", "AlternateMode:Modal\nOracle:"),
                script.replace("Oracle:", "A:SP$ Draw | Cost$ 1\nOracle:"),
                script.replace(reminder, "Delve"),
                script + " Draw a card.",
            ]:
                with self.subTest(script=change):
                    self.assertIsNone(tap_payment_base(change))
            extra = script.replace("Oracle:", "T:Mode$ Drawn | Execute$ Unknown\nOracle:")
            self.assertFalse(safe_family(tap_payment_base(extra)))

    def test_spell_effect_alone_does_not_verify_payment(self):
        for tag in TAP_TO_PAY:
            row = dict(name="Trial", status="active", features=features("K:" + tag),
                       cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
            missing, = missing_mechanic_cases([row])
            self.assertEqual(missing["case"], "catalog_convoke::each_assisted_spell_pays_once")
