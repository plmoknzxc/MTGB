from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Trial
ManaCost:B
Types:Instant
A:SP$ Mana | Produced$ B | Amount$ 3 | SpellDescription$ Add {B}{B}{B}.
Oracle:Add {B}{B}{B}."""


class RitualGuard(unittest.TestCase):
    def test_fixed_unrestricted_mana_only(self):
        self.assertTrue(safe_family(SCRIPT))
        self.assertTrue(safe_family(SCRIPT.replace("B | Amount$ 3", "B B B")))
        for old, new in (("Amount$ 3", "Amount$ X"), ("Amount$ 3", "Amount$ 2"),
                         ("Produced$ B", "Produced$ R"), ("Produced$ B", "Produced$ B B"),
                         ("Produced$", "Cost$ B Sac<1/Creature> | Produced$"),
                         ("Amount$", "RestrictValid$ Spell.Creature | Amount$"),
                         ("Oracle:Add", "Oracle:May add")):
            with self.subTest(change=new):
                self.assertFalse(safe_family(SCRIPT.replace(old, new)))

    def test_needs_resolution_not_mana_ability(self):
        row = dict(name="Trial", status="active", features=features(SCRIPT), cases=[])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_spells::cast_and_resolve_every_fixed_spell")
