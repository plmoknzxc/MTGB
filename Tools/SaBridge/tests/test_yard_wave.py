import unittest
from unittest.mock import patch

from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import target_chain


class YardWave(unittest.TestCase):
    script = """Name:Example
ManaCost:1 B
Types:Sorcery
A:SP$ ChangeZone | Origin$ Graveyard | Destination$ Battlefield | ValidTgts$ Creature.YouOwn+cmcLE3 | Tapped$ True | SpellDescription$ Return target creature card with mana value 3 or less from your graveyard to the battlefield tapped.
Oracle:Return target creature card with mana value 3 or less from your graveyard to the battlefield tapped."""

    def parse(self,script):
        with patch.object(target_chain,"localized",return_value={"Example":"将目标生物牌从你的坟墓场横置移回战场。"}):
            return target_chain.yard_profile(script)

    def test_boundaries(self):
        spec=self.parse(self.script)
        self.assertEqual(spec["target"],"Yard:Creature.YouOwn+cmcLE3")
        self.assertEqual(spec["ops"],[["YardTapped",0,0]])
        for a,b in [
            ("+cmcLE3","+cmcLE2"),("YouOwn","OppOwn"),("Tapped$ True","Tapped$ False"),
            ("Origin$ Graveyard","Origin$ Battlefield"), ("Destination$ Battlefield","Destination$ Hand"),
            ("ValidTgts","TgtZone$ Hand | ValidTgts"), ("ValidTgts","TargetMax$ 2 | ValidTgts"),
            ("ValidTgts","SubAbility$ Draw | ValidTgts"), ("ValidTgts","Condition$ Metalcraft | ValidTgts"),
            ("SpellDescription","GainControl$ True | SpellDescription"), ("Oracle:","K:Flashback:1 B\nOracle:"),
            ("Oracle:","Oracle:Draw a card. "), ("A:SP","A:AB")]:
            with self.subTest(a=a,b=b):
                self.assertIsNone(self.parse(self.script.replace(a,b)))

    def test_opponent_requires_control(self):
        rule="Put target creature card from an opponent's graveyard onto the battlefield under your control."
        script=self.script.split("ValidTgts")[0]+"ValidTgts$ Creature.OppOwn | GainControl$ True | SpellDescription$ "+rule+"\nOracle:"+rule
        self.assertEqual(self.parse(script)["ops"][0][0],"YardPlay")
        self.assertIsNone(self.parse(script.replace("GainControl$ True | ","")))
        self.assertIsNone(self.parse(script.replace("an opponent's","your")))

    def test_exact_library_position(self):
        rule="Put target card from a graveyard on the bottom of its owner's library."
        script=self.script.split("Destination")[0]+"Destination$ Library | LibraryPosition$ -1 | ValidTgts$ Card | SpellDescription$ "+rule+"\nOracle:"+rule
        self.assertEqual(self.parse(script)["ops"][0][0],"YardBottom")
        for pos in ["0","1","X"]:
            self.assertIsNone(self.parse(script.replace("-1",pos)))
