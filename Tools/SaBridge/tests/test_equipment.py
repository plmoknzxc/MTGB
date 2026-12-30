"""Equipment needs a matching printed modifier, cost and targeting rule."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import activation_metadata, equipment_family
from migration import features, missing_mechanic_cases


SCRIPT = r"""Name:Test Tool
ManaCost:1
Types:Artifact Equipment
S:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 1 | AddToughness$ 2 | AddKeyword$ Vigilance | Description$ Equipped creature gets +1/+2 and has vigilance.
K:Equip:2
Oracle:Equipped creature gets +1/+2 and has vigilance.\nEquip {2}"""


class EquipmentGuard(unittest.TestCase):
    def test_exact_terms(self):
        spec = equipment_family(SCRIPT)
        self.assertEqual(spec, ("Equip", "2", 0, "Creature.YouCtrl"))
        self.assertEqual(activation_metadata(spec, SCRIPT.splitlines()),
                         ("Equip", "佩带{2}", "将此武具附着于目标由你操控的生物。"))
        for old, new in (("Equip:2", "Equip:1"), ("Equip:2", "Equip:2:Creature.Legendary"),
                         ("Equip:2", "Equip:2:::AlternateCost$ Discard<1/Card>"),
                         ("Creature.EquippedBy", "Creature"), ("AddPower$ 1", "AddPower$ 2"),
                         ("AddKeyword$ Vigilance", "AddKeyword$ Vigilance & Haste"),
                         ("+1/+2", "+1/-2"), ("Equip {2}", "Equip {2} only once each turn."),
                         ("AddPower$ 1", "AddPower$ 5 | AddPower$ 1"),
                         ("Oracle:", "K:Flash\nOracle:"), ("ManaCost:1", "ManaCost:X")):
            with self.subTest(change=new):
                self.assertIsNone(equipment_family(SCRIPT.replace(old, new)))

    def test_equipment_requires_moving_and_detaching(self):
        row = dict(name="Test Tool", status="active", features=features(SCRIPT),
                   cases=["catalog_simple_activations::every_fixed_activation_has_the_printed_cost_targets_and_effect"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_equipment::equip_move_and_detach")
