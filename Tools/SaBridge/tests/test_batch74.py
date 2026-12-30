import sys
import unittest
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from target_chain import profile

class FamilyBoundaries(unittest.TestCase):
    def test_tribe_control_and_exclusion(self):
        script=r"""Name:Legion Lieutenant
ManaCost:W B
Types:Creature Vampire Knight
PT:2/2
S:Mode$ Continuous | Affected$ Vampire.YouCtrl+Other | AddPower$ 1 | AddToughness$ 1 | Description$ Other Vampires you control get +1/+1.
Oracle:Other Vampires you control get +1/+1."""
        self.assertEqual(profile(script)["target"],"own_other:Vampire")
        for variant in ("Vampire.Other","Vampire.YouCtrl","Zombie.YouCtrl+Other","Creature.YouCtrl"):
            self.assertIsNone(profile(script.replace("Vampire.YouCtrl+Other",variant)))
        self.assertIsNone(profile(script.replace("AddPower$ 1","AddPower$ 2")))

    def test_tap_mana(self):
        script="""Name:Gold Myr
ManaCost:2
Types:Artifact Creature Myr
PT:1/1
A:AB$ Mana | Cost$ T | Produced$ W | SpellDescription$ Add {W}.
Oracle:{T}: Add {W}."""
        self.assertEqual(profile(script)["target"],"W")
        for variant in ("Any","U","W | Amount$ 2","W | RestrictValid$ Spell.Artifact"):
            self.assertIsNone(profile(script.replace("Produced$ W","Produced$ "+variant)))

    def test_optional_recovery(self):
        script="""Name:Gravedigger
ManaCost:3 B
Types:Creature Zombie
PT:2/2
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | OptionalDecider$ You | Execute$ TrigReturn | TriggerDescription$ When this creature enters, you may return target creature card from your graveyard to your hand.
SVar:TrigReturn:DB$ ChangeZone | ValidTgts$ Creature.YouOwn | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Hand
Oracle:When this creature enters, you may return target creature card from your graveyard to your hand."""
        self.assertTrue(profile(script)["optional"])
        self.assertIsNone(profile(script.replace("OptionalDecider$ You | ","")))
        self.assertIsNone(profile(script.replace("OptionalDecider$ You","OptionalDecider$ Opponent")))
        self.assertIsNone(profile(script.replace("you may ","")))

    def test_self_return_requires_reviewed_script(self):
        script="""Name:Darting Merfolk
ManaCost:1 U
Types:Creature Merfolk
PT:1/1
A:AB$ ChangeZone | Cost$ U | Origin$ Battlefield | Destination$ Hand | Defined$ Self | SpellDescription$ Return this creature to its owner's hand.
Oracle:{U}: Return this creature to its owner's hand.
"""
        self.assertEqual(profile(script)["target"], "BounceSelf")
        self.assertIsNone(profile(script.replace("Darting Merfolk", "Unreviewed Merfolk")))
        with self.assertRaisesRegex(ValueError, "Recheck Limited window"):
            profile(script.replace("Cost$ U", "Cost$ 0"))

    def test_player_scope_and_count(self):
        script="""Name:Mind Rot
ManaCost:2 B
Types:Sorcery
A:SP$ Discard | ValidTgts$ Player | NumCards$ 2 | Mode$ TgtChoose | SpellDescription$ Target player discards two cards.
Oracle:Target player discards two cards."""
        self.assertEqual(profile(script)["ops"],[["TargetDiscard",2,0]])
        self.assertIsNone(profile(script.replace("Player","Opponent")))
        self.assertIsNone(profile(script.replace("NumCards$ 2","NumCards$ 1")))
        self.assertIsNone(profile(script.replace("TgtChoose","Random")))
