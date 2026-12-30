import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target_chain import profile

AFFLICT = r"""Name:Afflict
ManaCost:2 B
Types:Instant
A:SP$ Pump | ValidTgts$ Creature | TgtPrompt$ Select target creature | NumAtt$ -1 | NumDef$ -1 | SubAbility$ DBDraw | SpellDescription$ Target creature gets -1/-1 until end of turn. Draw a card.
SVar:DBDraw:DB$ Draw | NumCards$ 1
Oracle:Target creature gets -1/-1 until end of turn.\nDraw a card."""

PEGASUS = r"""Name:Arborea Pegasus
ManaCost:3 W
Types:Creature Pegasus
PT:2/3
K:Flying
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigPump | TriggerDescription$ When this creature enters, target creature gets +1/+1 and gains flying until end of turn.
SVar:TrigPump:DB$ Pump | ValidTgts$ Creature | TgtPrompt$ Select target creature | NumAtt$ 1 | NumDef$ 1 | KW$ Flying
Oracle:Flying\nWhen this creature enters, target creature gets +1/+1 and gains flying until end of turn."""


JAILER = """Name:Akroan Jailer
ManaCost:W
Types:Creature Human Soldier
PT:1/1
A:AB$ Tap | Cost$ 2 W T | ValidTgts$ Creature | SpellDescription$ Tap target creature.
Oracle:{2}{W}, {T}: Tap target creature."""


CATERPILLAR = """Name:Caustic Caterpillar
ManaCost:G
Types:Creature Insect
PT:1/1
A:AB$ Destroy | Cost$ 1 G Sac<1/CARDNAME> | ValidTgts$ Artifact,Enchantment | SpellDescription$ Destroy target artifact or enchantment.
Oracle:{1}{G}, Sacrifice this creature: Destroy target artifact or enchantment."""


RECOVERY = """Name:Disentomb
ManaCost:B
Types:Sorcery
A:SP$ ChangeZone | ValidTgts$ Creature.YouOwn | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Hand | SpellDescription$ Return target creature card from your graveyard to your hand.
Oracle:Return target creature card from your graveyard to your hand."""


class TargetChainTest(unittest.TestCase):
    def test_recovery_requires_own_graveyard_and_exact_type(self):
        spec=profile(RECOVERY)
        self.assertEqual(spec["ops"],[["Recover",0,0]])
        self.assertEqual(spec["target"],"Creature.YouOwn")
        self.check_changes(RECOVERY,[
            ("Creature.YouOwn","Creature"), ("Creature.YouOwn","Creature.OppOwn"),
            ("Creature.YouOwn","Artifact.YouOwn"), ("Origin$ Graveyard","Origin$ Exile"),
            ("TgtZone$ Graveyard","TgtZone$ Library"), ("Destination$ Hand","Destination$ Battlefield"),
            ("TgtZone$","TargetMin$ 0 | TgtZone$"), ("your graveyard","a graveyard"),
            ("your hand","the battlefield"), ("creature card","artifact card"),
        ])

    def test_self_sacrifice_cannot_be_replaced_by_another_cost(self):
        spec=profile(CATERPILLAR)
        self.assertTrue(spec["sacrifice"])
        self.assertEqual(spec["cost"],"{1}{G}，牺牲此生物")
        self.assertEqual(spec["ops"],[["Destroy",0,0]])
        self.check_changes(CATERPILLAR,[
            ("Sac<1/CARDNAME>","Sac<1/Creature>"),
            ("Sac<1/CARDNAME>","Sac<1/Artifact>"),
            ("1 G Sac","1 G T Sac"), ("1 G Sac","1 GSac"),
            ("1 G Sac","1 G PayLife<1> Sac"),
            ("Sacrifice this creature","Sacrifice this artifact"),
            ("Artifact,Enchantment","Enchantment"),
            ("SpellDescription$","SorcerySpeed$ True | SpellDescription$"),
        ])

    def test_activation_cost_and_cardinality(self):
        spec=profile(JAILER)
        self.assertEqual(spec["event"],"target_activate")
        self.assertEqual(spec["cost"],"{2}{W}, {T}")
        self.assertEqual(spec["trigger"],"横置目标生物。")
        self.check_changes(JAILER,[
            ("2 W T","2 W"), ("2 W T","1 W T"), ("2 W T","2 W T Sac<1/CARDNAME>"),
            ("Tap |","Untap |"), ("Creature |","Creature.OppCtrl |"),
            ("Cost$", "TargetMax$ 2 | Cost$"), ("Cost$", "TargetMin$ 0 | Cost$"),
            ("Oracle:", "A:AB$ Draw | Cost$ T\nOracle:"),
            ("Oracle:", "SVar:Unmapped:DB$ Draw\nOracle:"),
        ])
        self.assertIsNone(profile(JAILER.replace("2 W T","1 W T").replace("{2}","{1}")))

    def check_changes(self, script, edits):
        for a,b in edits:
            with self.subTest(field=a, change=b):
                self.assertIn(a,script)
                self.assertIsNone(profile(script.replace(a,b)))

    def test_target_and_followup(self):
        spec=profile(AFFLICT)
        self.assertEqual(spec["ops"],[["Pump",-1,-1],["Draw",1,0]])
        self.assertEqual(spec["event"],"target_spell")
        self.assertIn("抓一张牌",spec["trigger"])
        self.check_changes(AFFLICT,[
            ("ValidTgts$ Creature","ValidTgts$ Creature.OppCtrl"),
            ("TgtPrompt$", "TargetMin$ 0 | TgtPrompt$"),
            ("TgtPrompt$", "TargetMax$ 2 | TgtPrompt$"),
            ("NumDef$ -1","NumDef$ -2"),
            ("SubAbility$ DBDraw","SubAbility$ Missing"),
            ("NumCards$ 1","NumCards$ 2"),
            ("NumCards$ 1","Defined$ TargetedController | NumCards$ 1"),
            ("NumCards$ 1","NumCards$ 1 | SubAbility$ DBDraw"),
            ("Oracle:","SVar:More:DB$ Draw | NumCards$ 1\nOracle:"),
            ("until end of turn","until your next turn"),
            ("Oracle:Target", "Oracle:Draw a card. Target"),
        ])

    def test_enter_trigger(self):
        spec=profile(PEGASUS)
        self.assertEqual(spec["event"],"target_enter")
        self.assertEqual(spec["ops"],[["Pump",1,1],["Flying",0,0]])
        self.check_changes(PEGASUS,[
            ("K:Flying","K:Haste"),
            ("KW$ Flying","KW$ Reach"),
            ("Execute$", "OptionalDecider$ You | Execute$"),
            ("Card.Self","Creature.Other"),
            ("Origin$ Any","Origin$ Hand"),
            ("target creature gets","another target creature gets"),
        ])
