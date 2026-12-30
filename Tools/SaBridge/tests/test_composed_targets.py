"""Reject a near match if only one half of a composed effect is covered."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import casting_variants
import target_chain


class ComposedTargetsTests(unittest.TestCase):
    def test_combat_filter_and_cost_must_match(self):
        script = """Name:Trial
ManaCost:W
Types:Creature Human
PT:1/1
A:AB$ Pump | Cost$ T | ValidTgts$ Creature.attacking | NumAtt$ +1 | NumDef$ +1 | SpellDescription$ Target attacking creature gets +1/+1 until end of turn.
Oracle:{T}: Target attacking creature gets +1/+1 until end of turn."""
        text = "{T}：目标进行攻击的生物得+1/+1直到回合结束。"
        self.assertEqual(target_chain.targeted(script, text)["target"], "Creature.attacking")
        for old, new in (("Creature.attacking", "Creature.blocking"), ("Cost$ T", "Cost$ 1 T"),
                         ("NumDef$ +1", "NumDef$ +2"), ("Creature.attacking", "Creature.attacking+YouCtrl")):
            with self.subTest(change=new):
                self.assertIsNone(target_chain.targeted(script.replace(old, new), text))

    def test_optional_death_recipient_and_magnitude(self):
        script = """Name:Trial
ManaCost:R
Types:Creature Goblin
PT:1/1
T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | OptionalDecider$ You | Execute$ Hit | TriggerDescription$ When this creature dies, you may have it deal 1 damage to any target.
SVar:Hit:DB$ DealDamage | ValidTgts$ Any | NumDmg$ 1
Oracle:When this creature dies, you may have it deal 1 damage to any target."""
        text = "当此生物死去时，你可以令它对任意一个目标造成1点伤害。"
        self.assertTrue(target_chain.targeted(script, text)["optional"])
        for old, new in (("OptionalDecider$ You", "OptionalDecider$ Opponent"),
                         ("OptionalDecider$ You | ", ""), ("NumDmg$ 1", "NumDmg$ 2")):
            with self.subTest(change=new):
                self.assertIsNone(target_chain.targeted(script.replace(old, new), text))

    def test_life_gain_after_removal_preserves_controller(self):
        script = """Name:Trial
ManaCost:4 B B
Types:Creature Vampire
PT:4/4
T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Kill | TriggerDescription$ When this creature dies, destroy target creature an opponent controls and you gain 4 life.
SVar:Kill:DB$ Destroy | ValidTgts$ Creature.OppCtrl | SubAbility$ Gain
SVar:Gain:DB$ GainLife | Defined$ You | LifeAmount$ 4
Oracle:When this creature dies, destroy target creature an opponent controls and you gain 4 life."""
        text = "当此生物死去时，消灭目标由对手操控的生物，且你获得4点生命。"
        spec = target_chain.targeted(script, text)
        self.assertEqual([op[0] for op in spec["ops"]], ["Destroy", "GainLife"])
        for old, new in (("Creature.OppCtrl", "Creature"), ("Defined$ You", "Defined$ Opponent"),
                         ("LifeAmount$ 4", "LifeAmount$ 3"), (" | SubAbility$ Gain", "")):
            with self.subTest(change=new):
                self.assertIsNone(target_chain.targeted(script.replace(old, new), text))

    def test_dies_is_not_any_zone_change(self):
        script = """Name:Trial
ManaCost:2
Types:Artifact Creature Construct
PT:1/1
T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Hit | TriggerDescription$ When this creature dies, it deals 2 damage to any target.
SVar:Hit:DB$ DealDamage | ValidTgts$ Any | NumDmg$ 2
Oracle:When this creature dies, it deals 2 damage to any target."""
        text = "当此生物死去时，它对任意一个目标造成2点伤害。"
        self.assertEqual(target_chain.targeted(script, text)["event"], "target_death")
        for old, new in (("Graveyard", "Exile"), ("Battlefield", "Hand"),
                         ("Card.Self", "Creature.YouCtrl"), ("dies", "enters"), ("NumDmg$ 2", "NumDmg$ 3")):
            with self.subTest(change=new):
                self.assertIsNone(target_chain.targeted(script.replace(old, new), text))

    @patch("casting_variants.localized", return_value={"Trial": r"对任意一个目标造成1点伤害。\n循环{R}"})
    def test_cycling_requires_valid_spell_and_hand_action(self, _):
        script = r"""Name:Trial
ManaCost:R
Types:Instant
K:Cycling:R
A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 1 | SpellDescription$ Trial deals 1 damage to any target.
Oracle:Trial deals 1 damage to any target.\nCycling {R}"""
        spec = casting_variants.cycling(script)
        self.assertEqual((spec["event"], spec["cycling"]), ("target_spell", "R"))
        self.assertNotIn("循环", spec["trigger"])
        for old, new in (("NumDmg$ 1", "NumDmg$ 3"), ("Cycling:R", "Cycling:U"),
                         ("Cycling:R", "Cycling:R\nK:Cycling:R"), ("{R}", "{U}"),
                         ("Cycling {R}", "Cycling {R} (Draw two cards.)")):
            with self.subTest(change=new):
                self.assertIsNone(casting_variants.cycling(script.replace(old, new)))
