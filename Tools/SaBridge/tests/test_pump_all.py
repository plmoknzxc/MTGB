from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import group_pump_family
from migration import features, missing_mechanic_cases


class GroupModifiers(unittest.TestCase):
    def test_only_complete_matching_global_effect(self):
        script = """Name:Charge
ManaCost:W
Types:Instant
A:SP$ PumpAll | ValidCards$ Creature.YouCtrl | NumAtt$ +1 | NumDef$ +1 | SpellDescription$ Creatures you control get +1/+1 until end of turn.
Oracle:Creatures you control get +1/+1 until end of turn."""
        self.assertEqual(group_pump_family(script),
                         ("直到回合结束，由你操控的所有生物得+1/+1。", False, [1, 1], "", False))
        for old, new in (("YouCtrl", "OppCtrl"), ("YouCtrl", "White+YouCtrl"),
                         ("ValidCards", "ValidTgts"), ("NumDef$ +1", "NumDef$ +2"),
                         ("NumAtt$", "NumAtt$ +1 | NumAtt$"), ("Oracle:", "Oracle:Other "),
                         ("SpellDescription$", "SubAbility$ More | SpellDescription$"),
                         ("end of turn", "your next turn")):
            with self.subTest(change=new):
                self.assertIsNone(group_pump_family(script.replace(old, new)))
        row = dict(name="Charge", status="active", features=features(script),
                   cases=["catalog_pump::every_temporary_modifier"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_pump::groups_lock_on_resolution_and_expire")
