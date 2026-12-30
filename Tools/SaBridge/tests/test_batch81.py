import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import batch81

SKIFF = """Name:Sky Skiff
ManaCost:2
Types:Artifact Vehicle
PT:2/3
K:Flying
K:Crew:1
Oracle:Flying\\nCrew 1 (Tap any number of creatures you control with total power 1 or more: This Vehicle becomes an artifact creature until end of turn.)"""


class CrewProfile(unittest.TestCase):
    def test_printed_rules_and_cost_must_agree(self):
        self.assertEqual(batch81.profile(SKIFF)["ops"], [["Crew",1,0]])
        for old,new in (("Crew:1","Crew:2"), ("Crew:1","Crew:1:ActivationLimit$ 1"),
                        ("power 1","power 2"), ("K:Flying","K:Menace"),
                        ("Vehicle\n","Creature Vehicle\n"),("Oracle:","K:Haste\nOracle:")):
            self.assertIsNone(batch81.profile(SKIFF.replace(old,new)))
