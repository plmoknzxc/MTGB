import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import batch83


class CostAndFabricateProfiles(unittest.TestCase):
    def test_different_costs_same_output(self):
        text = ("Name:Fixture\nManaCost:3\nTypes:Artifact\n"
                "A:AB$ Mana | Cost$ T | Produced$ W | SpellDescription$ Add {W}.\n"
                "A:AB$ Mana | Cost$ Sac<1/CARDNAME> | Produced$ W | SpellDescription$ Add {W}.\n"
                r"Oracle:{T}: Add {W}.\nSacrifice this artifact: Add {W}.")
        self.assertEqual(batch83.profile(text)["ops"], [["W",1,0],["W",0,1]])
        for before,after in [("CARDNAME","Artifact"),("this artifact","an artifact"),
                             ("Produced$ W","Produced$ U"),("Cost$ T","Cost$ T PayLife<1>")]:
            self.assertIsNone(batch83.profile(text.replace(before,after)))

    def test_servo_and_count_must_agree(self):
        text = ("Name:Fixture\nManaCost:3\nTypes:Creature Elf\nPT:1/1\nK:Fabricate:2\n"
                "Oracle:Fabricate 2 (When this creature enters, put two +1/+1 counters on it "
                "or create two 1/1 colorless Servo artifact creature tokens.)")
        self.assertEqual(batch83.profile(text)["ops"], [["Fabricate",2,0]])
        for before,after in [(":2\n",":1\n"),("Servo","Thopter"),("two","three"),
                             ("K:Fabricate","K:Defender\nK:Fabricate")]:
            self.assertIsNone(batch83.profile(text.replace(before,after)))
