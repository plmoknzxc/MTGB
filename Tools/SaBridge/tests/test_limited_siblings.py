"""Structural matches may nominate a card, but must not relax admission."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from limited_siblings import effect_key
from limited_windows import profile


class LimitedSiblingTests(unittest.TestCase):
    def test_cross_type_and_price(self):
        a = ("Name:Source\nManaCost:U\nTypes:Creature Wizard\nPT:1/1\nK:Double Strike\n"
             "A:AB$ Draw | Cost$ 1 U T | NumCards$ 1 | SubAbility$ DBDiscard\n"
             "SVar:DBDiscard:DB$ Discard | Defined$ You | NumCards$ 1\nOracle:Draw, then discard.")
        b = ("Name:Other\nManaCost:2 R\nTypes:Legendary Artifact\n"
             "A:AB$ Draw | Cost$ 3 T | NumCards$ 2 | SubAbility$ DBDiscard\n"
             "SVar:DBDiscard:DB$ Discard | Defined$ You | NumCards$ 1\nOracle:Draw two, then discard.")
        self.assertEqual(effect_key(a), effect_key(b))
        self.assertNotEqual(effect_key(a), effect_key(b.replace("Defined$ You", "Defined$ Opponent")))
        self.assertNotEqual(effect_key(a), effect_key(b.replace("3 T", "3")))
        self.assertIsNone(profile(b))

    def test_missing_ability_must_fail_closed(self):
        with self.assertRaisesRegex(ValueError, "Recheck Limited window"):
            profile("Name:Skinshifter\nManaCost:1 G\nTypes:Creature Human\nPT:1/1")
