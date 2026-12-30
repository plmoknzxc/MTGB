from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Test Anthem
ManaCost:1 W W
Types:Enchantment
S:Mode$ Continuous | Affected$ Creature.YouCtrl | AddPower$ 1 | AddToughness$ 1 | Description$ Creatures you control get +1/+1.
Oracle:Creatures you control get +1/+1."""


class AnthemTests(unittest.TestCase):
    def test_keyword_source_needs_exact_scope_and_specific_regressions(self):
        source = SCRIPT.replace("Creature.YouCtrl", "Creature.Sliver+YouCtrl").replace(
            "AddPower$ 1 | AddToughness$ 1", "AddKeyword$ Menace").replace(
            "Creatures you control get +1/+1.", "Sliver creatures you control have menace.")
        self.assertTrue(safe_family(source))
        for old, new in [("YouCtrl", "OppCtrl"), ("Sliver+", ""), ("Menace", "Vigilance"),
                         ("Description$", "IsPresent$ Card.Self+tapped | Description$"),
                         ("Oracle:Sliver", "Oracle:Other Sliver"), ("have menace.", "have menace.\\nDraw a card.")]:
            with self.subTest(change=new):
                self.assertFalse(safe_family(source.replace(old, new)))
        row = dict(name="Test Anthem", status="active", features=features(source),
                   cases=["catalog_anthem::continuous_scope_and_source_removal"])
        self.assertEqual({m["case"] for m in missing_mechanic_cases([row])},
                         {"catalog_anthem::keyword_scope_and_source_removal",
                          "catalog_menace::menace_requires_a_group_or_no_block"})

    def test_scope_delta_and_printed_rule_must_agree(self):
        self.assertTrue(safe_family(SCRIPT))
        for old, new in [
                ("YouCtrl", "OppCtrl"), ("YouCtrl", "Other+YouCtrl"), ("YouCtrl", "YouCtrl+attacking"),
                ("AddPower$ 1", "AddPower$ 2"), ("AddToughness$ 1", "AddToughness$ -1"),
                ("Description$", "Condition$ Threshold | Description$"),
                ("Description$", "AddKeyword$ Flying | Description$"),
                ("Description$", "EffectZone$ Command | Description$"),
                ("Types:Enchantment", "Types:Vanguard"), ("Oracle:", "K:Flash\nOracle:"),
                ("Oracle:Creatures", "Oracle:Other creatures")]:
            with self.subTest(change=new):
                self.assertFalse(safe_family(SCRIPT.replace(old, new)))

    def test_needs_its_own_regression_and_excludes_attached_effects(self):
        row = dict(name="Test Anthem", status="active", features=features(SCRIPT),
                   cases=["catalog_pump::groups_lock_on_resolution_and_expire"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_anthem::continuous_scope_and_source_removal")
        for scope in ("EnchantedBy", "EquippedBy"):
            self.assertNotIn("effect:CreatureAnthem", features(SCRIPT.replace("YouCtrl", scope)))
