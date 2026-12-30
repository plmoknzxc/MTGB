"""Fail closed on partial rules, exotic land types and extra restrictions."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family

BASE = "Name:Test\nManaCost:1 U\nTypes:Creature Bird\nPT:2/2\n"
FLY = "K:Flying\nK:Landwalk:Island\nOracle:Flying, islandwalk"
RULE = "This creature can't be blocked."
STATIC = "S:Mode$ CantBlockBy | ValidAttacker$ Card.Self | Description$ " + RULE


class EvasionTest(unittest.TestCase):
    def test_restricted_blocker_must_match_the_whole_sentence(self):
        rule = "This creature can't be blocked by creatures with power 2 or less."
        limit = "S:Mode$ CantBlockBy | ValidAttacker$ Card.Self | ValidBlocker$ Creature.powerLE2"
        body = f"{limit} | Description$ {rule}\nOracle:{rule}"
        self.assertTrue(safe_family(BASE + body))
        for invalid in (body.replace("LE2", "GE2"), body.replace("LE2", "LE2+White"),
                        body.replace("Card.Self", "Creature.YouCtrl"),
                        body.replace("less", "greater", 1), body + " Draw a card.",
                        body.replace("S:Mode", "K:Flying\nS:Mode")):
            self.assertFalse(safe_family(BASE + invalid), invalid)

    def test_complete(self):
        for body in (FLY, "K:Hexproof\nOracle:Hexproof", "K:Shroud\nOracle:Shroud",
                     STATIC + "\nOracle:" + RULE, "K:Fear\nOracle:Fear",
                     "K:Flying\nK:Menace\nOracle:Flying, menace",
                     "K:Flying\nK:CARDNAME can't block.\nOracle:Flying\\nThis creature can't block."):
            self.assertTrue(safe_family(BASE + body), body)

    def test_incomplete(self):
        for body in (FLY.replace("islandwalk", "swampwalk"), FLY.replace("Flying,", ""),
                     FLY.replace("Landwalk:Island", "Landwalk:Land.Legendary"),
                     FLY + "\\nDraw a card.", FLY + "\nK:Menace", "K:Hexproof",
                     "K:Hexproof\nOracle:Shroud", "K:Shroud\nK:Shroud\nOracle:Shroud, Shroud",
                     STATIC.replace("Card.Self", "Creature.YouCtrl") + "\nOracle:" + RULE,
                     "T:Mode$ Attacks | Execute$ Trigger\n" + FLY):
            self.assertFalse(safe_family(BASE + body), body)
