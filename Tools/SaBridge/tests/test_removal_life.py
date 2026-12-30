from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import removal_family
from migration import features, missing_mechanic_cases


POWER = """Name:Trial
ManaCost:W
Types:Instant
A:SP$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Exile | SubAbility$ DBGain | SpellDescription$ Exile target creature. Its controller gains life equal to its power.
SVar:DBGain:DB$ GainLife | Defined$ TargetedController | LifeAmount$ X
SVar:X:TargetedLKICopy$CardPower
Oracle:Exile target creature. Its controller gains life equal to its power."""

FIXED = """Name:Trial
ManaCost:R W
Types:Instant
A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3 | SubAbility$ DBGain | SpellDescription$ CARDNAME deals 3 damage to any target and you gain 2 life.
SVar:DBGain:DB$ GainLife | Defined$ You | LifeAmount$ 2
Oracle:Trial deals 3 damage to any target and you gain 2 life."""


class RemovalLifeGuard(unittest.TestCase):
    def test_controller_and_last_known_power(self):
        self.assertEqual(removal_family(POWER), "放逐目标生物。其操控者获得等同于该生物力量的生命。")
        for old, new in (("TargetedController", "You"), ("CardPower", "CardToughness"),
                         ("TargetedLKICopy", "Targeted"), ("Exile |", "Hand |"),
                         ("Creature |", "Creature.tapped |"), ("DBGain |", "Other |")):
            with self.subTest(change=new):
                self.assertIsNone(removal_family(POWER.replace(old, new)))

    def test_amounts_and_beneficiary(self):
        self.assertEqual(removal_family(FIXED), "对任意一个目标造成3点伤害。你获得2点生命。")
        for old, new in (("Defined$ You", "Defined$ Opponent"), ("LifeAmount$ 2", "LifeAmount$ 3"),
                         ("NumDmg$ 3", "NumDmg$ 2"), ("Any |", "Any | TargetMin$ 0 |"),
                         ("Any |", "Any | ValidTgts$ Any |"), ("2 life.", "2 life if it dies.")):
            with self.subTest(change=new):
                self.assertIsNone(removal_family(FIXED.replace(old, new)))

    def test_payment_and_exile_alone_do_not_verify_power(self):
        row = dict(name="Trial", status="active", features=features(POWER),
                   cases=["catalog_removal::removal_checks_each_legal_and_illegal_target"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_removal::exile_uses_last_power_after_responses")
