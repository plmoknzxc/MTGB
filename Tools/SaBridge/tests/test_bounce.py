from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = r"""Name:Test Land
ManaCost:no cost
Types:Land
R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplacementResult$ Updated | ReplaceWith$ ETBTapped | Description$ This land enters tapped.
SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigBounce | TriggerDescription$ When this land enters, return a land you control to its owner's hand.
SVar:TrigBounce:DB$ ChangeZone | Origin$ Battlefield | Destination$ Hand | ChangeType$ Land.YouCtrl | Hidden$ True | Mandatory$ True | ChangeNum$ 1
A:AB$ Mana | Cost$ T | Produced$ W U | SpellDescription$ Add {W}{U}.
Oracle:This land enters tapped.\nWhen this land enters, return a land you control to its owner's hand.\n{T}: Add {W}{U}."""


class ReturnLand(unittest.TestCase):
    def test_no_extra_effects_or_mismatched_mana(self):
        self.assertTrue(safe_family(SCRIPT))
        for before, after in (("Land.YouCtrl", "Land"), ("ChangeNum$ 1", "ChangeNum$ 2"),
                              ("Mandatory$ True", "Mandatory$ False"), ("W U", "W B"),
                              ("{W}{U}", "{U}{W}"), ("return a land", "return another land"),
                              ("Hidden$ True", "Hidden$ True | SubAbility$ DBGainLife"),
                              ("Origin$ Battlefield", "Origin$ Library"),
                              ("Cost$ T", "Cost$ T PayLife<1>")):
            with self.subTest(change=after):
                self.assertFalse(safe_family(SCRIPT.replace(before, after)))

    def test_requires_own_regression(self):
        row = dict(name="Test Land", status="active", features=features(SCRIPT),
                   cases=["catalog_lands::every_source_enters_and_produces_exact_printed_mana"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_bounce::return_one_land_and_produce_both_units")
        row["cases"] = [missing["case"]]
        self.assertEqual(list(missing_mechanic_cases([row])), [])
