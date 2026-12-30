import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from modular import profile, printed_effects

RHINO = r"""Name:Siege Rhino
ManaCost:1 W B G
Types:Creature Rhino
PT:4/5
K:Trample
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigDrain | TriggerDescription$ When this creature enters, each opponent loses 3 life and you gain 3 life.
SVar:TrigDrain:DB$ LoseLife | Defined$ Player.Opponent | LifeAmount$ 3 | SubAbility$ DBGain
SVar:DBGain:DB$ GainLife | Defined$ You | LifeAmount$ 3
Oracle:Trample\nWhen this creature enters, each opponent loses 3 life and you gain 3 life."""


class ModularTest(unittest.TestCase):
    def test_fixed_chain(self):
        spec = profile(RHINO)
        self.assertEqual(spec["event"], "enter_self")
        self.assertEqual(spec["ops"], [["LoseLife", 0, 3], ["GainLife", 3, 0]])
        self.assertIn("每位对手", spec["trigger"])

    def test_reject_unverified_fields_or_disagreement(self):
        for old, new in [
            ("Origin$ Any", "Origin$ Hand"),
            ("Card.Self", "Creature.Other"),
            ("Execute$", "OptionalDecider$ You | Execute$"),
            ("Player.Opponent", "Player"),
            ("Defined$ You", "ValidTgts$ Player"),
            ("LifeAmount$ 3", "LifeAmount$ 2"),
            ("SubAbility$ DBGain", "SubAbility$ TrigDrain"),
            ("DB$ GainLife", "DB$ LoseLife"),
            ("K:Trample", "K:Trample\nK:Flying"),
            ("Oracle:", "SVar:Unused:DB$ Draw | NumCards$ 1\nOracle:"),
            ("loses 3 life and you gain 3 life", "gains 3 life and you lose 3 life"),
            ("each opponent loses", "target opponent loses"),
            ("When this creature enters", "When this creature dies"),
        ]:
            with self.subTest(change=new):
                self.assertIn(old, RHINO)
                self.assertIsNone(profile(RHINO.replace(old, new)))

    def test_blocked_once_vs_per_blocker(self):
        rule = "Whenever this creature becomes blocked{}, it gets +1/+1 until end of turn."
        self.assertEqual(printed_effects("Trial", rule.format(""), "blocked"), [["Pump", 1, 1]])
        self.assertIsNone(printed_effects("Trial", rule.format(" by a creature"), "blocked"))

    def test_same_actions_in_different_order(self):
        draw = "Draw two cards and lose 2 life."
        self.assertEqual(printed_effects("Trial", draw, "spell"), [["Draw", 2, 0], ["LoseLife", 2, 0]])
        reverse = "Lose 2 life and draw two cards."
        self.assertEqual(printed_effects("Trial", reverse, "spell"), [["LoseLife", 2, 0], ["Draw", 2, 0]])
