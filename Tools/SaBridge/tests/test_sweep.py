from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Trial
ManaCost:2 B
Types:Sorcery
A:SP$ DestroyAll | ValidCards$ Creature.Green | NoRegen$ True | SpellDescription$ Destroy all green creatures. They can't be regenerated.
Oracle:Destroy all green creatures. They can't be regenerated."""


class DestroyAllGuard(unittest.TestCase):
    def test_exact_scope_and_regeneration(self):
        self.assertTrue(safe_family(SCRIPT))
        self.assertTrue(safe_family(SCRIPT.replace("NoRegen$ True | ", "").replace(" They can't be regenerated.", "")))
        for old, new in (("Creature.Green", "Creature"), ("Creature.Green", "Creature.Black"),
                         ("green creatures", "green permanents"), ("NoRegen$ True | ", ""),
                         ("NoRegen$ True", "NoRegen$ False"), ("NoRegen", "UnlessCost$ PayLife<1> | NoRegen"),
                         ("Creature.Green", "Creature.Green | ValidCards$ Creature.Green")):
            with self.subTest(change=new):
                self.assertFalse(safe_family(SCRIPT.replace(old, new)))

    def test_payment_alone_does_not_prove_destruction(self):
        row = dict(name="Trial", status="active", features=features(SCRIPT),
                   cases=["catalog_convoke::each_assisted_spell_pays_once"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_spells::cast_and_resolve_every_fixed_spell")


DAMAGE = """Name:Trial
ManaCost:R
Types:Sorcery
A:SP$ DamageAll | ValidCards$ Creature.OppCtrl | ValidPlayers$ Player.Opponent | NumDmg$ 1 | SpellDescription$ CARDNAME deals 1 damage to each opponent and each creature they control.
Oracle:Trial deals 1 damage to each opponent and each creature they control."""


class MassDamageGuard(unittest.TestCase):
    def test_damage_and_both_selectors_must_match(self):
        self.assertTrue(safe_family(DAMAGE))
        for old, new in (("Creature.OppCtrl", "Creature"), ("Player.Opponent", "Player"),
                         ("NumDmg$ 1", "NumDmg$ 2"), ("NumDmg$ 1", "NumDmg$ X"),
                         ("NumDmg", "NoPrevention$ True | NumDmg")):
            with self.subTest(change=new):
                self.assertFalse(safe_family(DAMAGE.replace(old, new)))

    def test_fixed_damage_needs_effect_validation(self):
        row = dict(name="Trial", status="active", features=features(DAMAGE), cases=[])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_spells::cast_and_resolve_every_fixed_spell")
        with_cost = DAMAGE.replace("NumDmg", "Cost$ R Sac<1/Artifact> | NumDmg")
        self.assertNotIn("effect:FixedMassDamage", features(with_cost))
