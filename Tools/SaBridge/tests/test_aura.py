"""Admission and regression attribution for simple creature Auras."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import aura_family
from migration import features, missing_mechanic_cases


SCRIPT = r"""Name:Example
ManaCost:U
Types:Enchantment Aura
K:Enchant:Creature
S:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddPower$ 1 | AddToughness$ 1 | AddKeyword$ Flying | Description$ Enchanted creature gets +1/+1 and has flying.
Oracle:Enchant creature\nEnchanted creature gets +1/+1 and has flying."""


class AuraGuard(unittest.TestCase):
    def test_creature_and_unconditional_modifier(self):
        self.assertEqual(aura_family(SCRIPT), ("结附于生物。所结附的生物得+1/+1且具有飞行异能。", True))
        for old, new in (("K:Enchant:Creature", "K:Enchant:Creature.YouCtrl"),
                         ("Creature.EnchantedBy", "Creature.EquippedBy"),
                         ("AddPower$ 1", "AddPower$ 1 | Condition$ Threshold"),
                         ("AddPower$ 1", "AddPower$ 1 | AddAllCreatureTypes$ True"),
                         ("AddPower$ 1", "AddPower$ X"), ("AddKeyword$ Flying", "AddKeyword$ Reach"),
                         ("+1/+1", "+1/-1"), ("Enchant creature", "Enchant land"),
                         ("Oracle:", "K:Flash\nOracle:"), ("ManaCost:U", "ManaCost:X U")):
            with self.subTest(change=new):
                self.assertIsNone(aura_family(SCRIPT.replace(old, new)))

    def test_flash_requires_matching_timing_and_target(self):
        flash = SCRIPT.replace("K:Enchant", "K:Flash\nK:Enchant").replace("Oracle:", r"Oracle:Flash\n")
        self.assertEqual(aura_family(flash), aura_family(SCRIPT))
        for old, new in (("K:Flash", "K:Shroud"), (r"Flash\n", ""),
                         ("Creature.EnchantedBy", "Card.EnchantedBy"),
                         ("K:Enchant:Creature", "K:Enchant:Creature,Vehicle"),
                         ("Flash\\n", "Flash\\nFlying\\n")):
            with self.subTest(change=new):
                self.assertIsNone(aura_family(flash.replace(old, new)))

    def test_keyword_loss_and_power_only(self):
        rule = "Enchanted creature gets -6/-0 and loses flying."
        text = SCRIPT.split("AddPower")[0] + "AddPower$ -6 | RemoveKeyword$ Flying | Description$ " + rule
        text += "\nOracle:Enchant creature\\n" + rule
        self.assertEqual(aura_family(text), ("结附于生物。所结附的生物得-6/-0且失去飞行异能。", False))
        for old, new in (("-6/-0", "-6/-1"), ("RemoveKeyword", "AddKeyword"),
                         ("RemoveKeyword$ Flying", "RemoveKeyword$ Flying | Condition$ Threshold")):
            self.assertIsNone(aura_family(text.replace(old, new)))

    def test_requires_aura_case(self):
        row = dict(name="Example", status="active", features=features(SCRIPT),
                   cases=["catalog_equipment::equip_move_and_detach"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_aura::enchant_and_lose_host")
