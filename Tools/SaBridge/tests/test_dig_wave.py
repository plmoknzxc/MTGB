import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import dig_wave


class DigWave(unittest.TestCase):
    action="DigNum$ 4 | ChangeNum$ 1 | Optional$ True | ChangeValid$ Creature | Reveal$ True"
    rule="Look at the top four cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in any order."

    def spell(self, args, rule):
        return f"Name:Test\nManaCost:G\nTypes:Sorcery\nA:SP$ Dig | {args} | SpellDescription$ {rule}\nOracle:{rule}"

    @patch.object(dig_wave,"localized",return_value={"Test":"从四张中找一张生物牌。"})
    def test_unbounded(self,_):
        rule=self.rule.replace("a creature card","any number of creature cards").replace("put it","put the revealed cards")
        for mode in ("All | Optional$ True","Any"):
            script=self.spell(self.action.replace("1 | Optional$ True",mode),rule)
            spec=dig_wave.profile(script)
            self.assertEqual(spec["ops"][0],["spell",4,4])
            runtime=dig_wave.runtime(script,spec)
            self.assertEqual(runtime.count("Optional$ True"),1)
            self.assertIn("ChangeNum$ 4 | Optional$ True",runtime)

    @patch.object(dig_wave,"localized",return_value={"Test":"从四张中找一张生物牌。"})
    def test_private(self,_):
        script=self.spell(self.action,self.rule)
        spec=dig_wave.profile(script)
        self.assertEqual(spec["ops"],[["spell",4,1],["Bottom",1,1]])
        runtime=dig_wave.runtime(script,spec)
        self.assertIn("RevealChosen$ True",runtime)
        self.assertNotIn("Reveal$ True",runtime)
        for change in (" | RestRandomOrder$ True"," | DestinationZone2$ Graveyard"," | SubAbility$ Extra",
                       " | ChangeNum$ 2"," | DigNum$ 4"," | Defined$ Opponent"," | LibraryPosition2$ 0"):
            self.assertIsNone(dig_wave.profile(self.spell(self.action+change,self.rule)))
        for a,b in [("Creature","Artifact"),("True","False"),("4","3"),("1","2"),("Optional","Target")]:
            self.assertIsNone(dig_wave.profile(self.spell(self.action.replace(a,b),self.rule)))
        for a,b in [("four","three"),("may ",""),("any order","a random order"),("creature","artifact")]:
            self.assertIsNone(dig_wave.profile(self.spell(self.action,self.rule.replace(a,b))))

    @patch.object(dig_wave,"localized",return_value={"Test":"展示四张牌。"})
    def test_public(self,_):
        args=self.action+" | DestinationZone2$ Graveyard"
        rule="Reveal the top four cards of your library. You may put a creature card from among them into your hand. Put the rest into your graveyard."
        script=self.spell(args,rule)
        spec=dig_wave.profile(script)
        self.assertEqual(spec["ops"][1],["Mill",1,2])
        self.assertEqual(script,dig_wave.runtime(script,spec))
        self.assertIsNone(dig_wave.profile(script.replace(" | Reveal$ True","")))
        # A creature AND/OR a land cannot be implemented as two arbitrary hits.
        self.assertIsNone(dig_wave.profile(script.replace("ChangeNum$ 1","ChangeNum$ 2")
            .replace("Creature","Creature,Land").replace("creature card","creature card and/or a land card")))

    @patch.object(dig_wave,"localized",return_value={"Test":"异能"})
    def test_entry(self,_):
        rule="When this creature enters, "+self.rule.replace("Look","look")
        body=("Name:Test\nManaCost:1 G\nTypes:Creature Elf\nPT:2/1\nT:Mode$ ChangesZone | Origin$ Any | "
              "Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Find | TriggerDescription$ "+rule+
              "\nSVar:Find:DB$ Dig | "+self.action+"\nOracle:"+rule)
        self.assertEqual(dig_wave.profile(body)["ops"][0],["entry",4,1])
        for a,b in [("Card.Self","Creature.Other"),("Execute$ Find","Execute$ Bad"),
                    ("When this","Whenever this"),("Origin$ Any","Origin$ Hand"),("PT:2/1","PT:2/1\nK:Flying")]:
            self.assertIsNone(dig_wave.profile(body.replace(a,b)))
