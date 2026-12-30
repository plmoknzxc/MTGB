import hashlib
import json
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(HERE))
import mechanic_plan
from quantity_plan import propose
import scenarios171

SPELL = """Name:Fixture
ManaCost:2 W
Types:Sorcery
A:SP$ GainLife | Defined$ You | LifeAmount$ X | SpellDescription$ You gain 2 life for each creature you control.
SVar:X:Count$Valid Creature.YouCtrl/Times.2
Oracle:You gain 2 life for each creature you control."""
TRIGGER = r"""Name:Fixture
ManaCost:2 W
Types:Creature Human
PT:1/2
K:Flying
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigGain | TriggerDescription$ When this creature enters, you gain 1 life for each creature you control.
SVar:TrigGain:DB$ GainLife | Defined$ You | LifeAmount$ X
SVar:X:Count$Valid Creature.YouCtrl
Oracle:Flying\nWhen this creature enters, you gain 1 life for each creature you control."""


class QuantityPlans(unittest.TestCase):
    def test_shape_only_cannot_approve(self):
        self.assertEqual(propose(SPELL),["qty:own.Creature.Times2:cast.GainLife.self"])
        self.assertIsNone(scenarios171.profile(SPELL))
        self.assertEqual(propose(TRIGGER),["qty:own.Creature.base:enter.GainLife.self"])
        self.assertIsNone(scenarios171.profile(TRIGGER))

    def test_quantity_negative_controls(self):
        for old,new in [
                ("Times.2","Times.3"), ("Creature.YouCtrl","Creature.OppCtrl"),
                ("Creature.YouCtrl","Creature"), ("Creature.YouCtrl","Land.YouCtrl"),
                ("Valid Creature.YouCtrl","ValidGraveyard Creature.YouOwn"),
                ("LifeAmount$ X","LifeAmount$ 2"), ("Defined$ You","Defined$ Opponent"),
                ("SP$ GainLife","SP$ Draw"), ("Times.2","Times.2/Plus.1"),
                ("Defined$ You","Defined$ You | Defined$ You"),
                ("LifeAmount$ X","LifeAmount$ X | SubAbility$ DBGain"),
                ("Oracle:You","Oracle:Then you"), ("Oracle:","SVar:Y:Count$Domain\nOracle:")]:
            with self.subTest(change=new),self.assertRaises(ValueError):
                propose(SPELL.replace(old,new))

    def test_whole_card_and_entry_context(self):
        for old,new in [
                ("K:Flying","K:Trample"), ("K:Flying","K:Flying\nK:Flying"),
                ("K:Flying","K:Flying\nK:Partner"), ("Card.Self","Creature.YouCtrl"),
                ("Destination$ Battlefield","Destination$ Graveyard"), ("Execute$ TrigGain","Execute$ Unknown"),
                ("Execute$ TrigGain","Execute$ TrigGain | OptionalDecider$ You"),
                ("SVar:TrigGain:","SVar:Other:")]:
            with self.subTest(change=new),self.assertRaises(ValueError):
                propose(TRIGGER.replace(old,new))

    def test_preserve_count_dependencies(self):
        parts = mechanic_plan.split(SPELL)
        self.assertIn(("count","X","Valid Creature.YouCtrl/Times.2"),parts)
        for changed in ("Creature.OppCtrl/Times.2","Creature.YouCtrl","Creature.YouCtrl/Times.3"):
            self.assertNotEqual(parts,mechanic_plan.split(SPELL.replace("Creature.YouCtrl/Times.2",changed)))
        self.assertIsNone(mechanic_plan.split(SPELL.replace("Count$Valid Creature.YouCtrl/Times.2","Count$")))

    def test_existing_manifest_is_immutable(self):
        cases = json.loads((HERE/"scenarios180.json").read_bytes())
        self.assertEqual(len(cases),122)
        for name,(sha,paths) in cases.items():
            self.assertEqual(len(bytes.fromhex(sha)),32)
            self.assertEqual(len(paths),1)
            self.assertTrue(paths[0].startswith("qty:"))
            with self.assertRaisesRegex(ValueError,"Stale"):
                scenarios171.profile(SPELL.replace("Name:Fixture","Name:"+name))
