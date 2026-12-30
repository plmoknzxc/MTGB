"""Check the shape guard independently of SA's damage calculation."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from damage import scaling_damage


METALCRAFT = r"""Name:Test Blast
ManaCost:R
Types:Instant
A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ X | SpellDescription$ Test Blast deals 2 damage to any target. Metalcraft — Test Blast deals 4 damage instead if you control three or more artifacts.
SVar:X:Count$Compare Y GE3.4.2
SVar:Y:Count$Valid Artifact.YouCtrl
Oracle:Test Blast deals 2 damage to any target.\nMetalcraft — Test Blast deals 4 damage instead if you control three or more artifacts."""

LANDS = """Name:Test Tremor
ManaCost:2 R
Types:Sorcery
A:SP$ DealDamage | ValidTgts$ Creature | TgtPrompt$ Select target creature | NumDmg$ X | SpellDescription$ CARDNAME deals damage to target creature equal to the number of lands you control.
SVar:X:Count$Valid Land.YouCtrl
Oracle:Test Tremor deals damage to target creature equal to the number of lands you control."""


class ScalingDamageGuard(unittest.TestCase):
    def test_checked_description(self):
        self.assertEqual(scaling_damage(METALCRAFT), "对任意一个目标造成2点伤害。如果你操控三个或更多神器，则改为造成4点伤害。")
        self.assertEqual(scaling_damage(LANDS), "对目标生物造成伤害，其数量等同于由你操控的地数量。")

    def test_wrong_formula_or_target(self):
        for script, old, change in (
            (LANDS, "Land.YouCtrl", "Land.OppCtrl"),
            (LANDS, "ValidTgts$ Creature", "ValidTgts$ Player"),
            (LANDS, "Select target creature", "Select any target"),
            (LANDS, "lands you control", "creatures you control"),
            (LANDS, "ManaCost:2 R", "ManaCost:X R"),
            (METALCRAFT, "GE3.4.2", "GE2.4.2"),
            (METALCRAFT, "Artifact.YouCtrl", "Creature.YouCtrl"),
            (METALCRAFT, "SVar:Y:", "SVar:Z:"),
            (METALCRAFT, "deals 4", "deals 5"),
        ):
            with self.subTest(old=old, change=change):
                self.assertIn(old, script)
                self.assertIsNone(scaling_damage(script.replace(old, change)))

    def test_not_a_single_resolving_effect(self):
        for field in ("Cost$ Sac<1/Creature>", "TargetMax$ 2", "NumDmg$ X", "TargetMin$ 0",
                      "DamageSource$ Targeted", "SubAbility$ DBDraw", "ReplaceDyingDefined$ Targeted"):
            with self.subTest(field=field):
                self.assertIsNone(scaling_damage(LANDS.replace("NumDmg$ X", "NumDmg$ X | " + field)))
        for extra in ("K:Flashback:2 R", "SVar:Y:Count$Domain", "SVar:X:Count$Valid Creature.YouCtrl"):
            with self.subTest(extra=extra):
                self.assertIsNone(scaling_damage(LANDS.replace("Oracle:", extra + "\nOracle:")))


if __name__ == "__main__":
    unittest.main()
