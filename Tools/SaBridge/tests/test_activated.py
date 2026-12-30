"""Reject script/Oracle mismatches before a card enters the SA catalog."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from activated import activated_family
from catalog import activation_metadata


DRAW = """Name:Test Book
ManaCost:1 U
Types:Artifact Book
A:AB$ Draw | Cost$ 1 U T Sac<1/CARDNAME> | NumCards$ 2 | SpellDescription$ Draw two cards.
Oracle:{1}{U}, {T}, Sacrifice this artifact: Draw two cards."""

MILL = """Name:Test Adept
ManaCost:U
Types:Creature Human Wizard
PT:1/1
A:AB$ Mill | Cost$ T | ValidTgts$ Player | TgtPrompt$ Select target player | NumCards$ 1 | SpellDescription$ Target player mills a card.
Oracle:{T}: Target player mills a card."""

LIFE = """Name:Test Cup
ManaCost:0
Types:Artifact
A:AB$ GainLife | Cost$ 2 T | Defined$ You | LifeAmount$ 1 | SpellDescription$ You gain 1 life.
Oracle:{2}, {T}: You gain 1 life."""

DAMAGE = r"""Name:Test Goblin
ManaCost:R
Types:Creature Goblin
PT:1/1
K:Haste
A:AB$ DealDamage | Cost$ T Sac<1/CARDNAME> | ValidTgts$ Any | NumDmg$ 1 | SpellDescription$ CARDNAME deals 1 damage to any target.
Oracle:Haste\n{T}, Sacrifice this creature: It deals 1 damage to any target."""


class ActivatedGuard(unittest.TestCase):
    def test_chosen_sacrifice_is_a_complete_cost(self):
        script = """Name:Dockside Chef
ManaCost:B
Types:Enchantment Creature Human Citizen
PT:1/2
A:AB$ Draw | Cost$ 1 B Sac<1/Artifact;Creature/artifact or creature> | NumCards$ 1 | SpellDescription$ Draw a card.
Oracle:{1}{B}, Sacrifice an artifact or creature: Draw a card."""
        self.assertEqual(activation_metadata(activated_family(script), script.splitlines()),
                         ("Draw(1)", "{1}{B}，牺牲一个神器或生物", "抓一张牌。"))
        for old, new in (("Sac<1/", "Sac<2/"), ("B Sac<", "BSac<"),
                         ("Artifact;Creature", "Creature.Other"), ("an artifact or creature", "a creature"),
                         ("Sac<", "Sac<1/CARDNAME> Sac<"), ("NumCards$", "ValidTgts$ Player | NumCards$")):
            with self.subTest(change=new):
                self.assertIsNone(activated_family(script.replace(old, new)))

    def test_complete_rules(self):
        self.assertEqual(activated_family(DRAW), ("Draw", "1 U T Sac<1/CARDNAME>", 2, ""))
        self.assertEqual(activated_family(MILL), ("Mill", "T", 1, "Player"))
        self.assertEqual(activated_family(LIFE), ("GainLife", "2 T", 1, ""))
        self.assertEqual(activated_family(DAMAGE), ("DealDamage", "T Sac<1/CARDNAME>", 1, "Any"))

    def test_unverified_fields_and_mismatches(self):
        for script, old, change in (
            (DRAW, "1 U T", "1 U"), (DRAW, "Sac<1/CARDNAME>", "Sac<1/Artifact>"),
            (DRAW, "NumCards$ 2", "NumCards$ 3"), (DRAW, "Cost$ ", "Cost$ T | Cost$ "),
            (DRAW, "Cost$ ", "SubAbility$ DBDraw | Cost$ "),
            (DRAW, "Cost$ ", "ActivationZone$ Graveyard | Cost$ "),
            (MILL, "ValidTgts$ Player", "ValidTgts$ Creature"),
            (MILL, "Cost$ T", "Cost$ 0"), (MILL, "{T}:", "{2}, {T}:"),
            (MILL, "TgtPrompt$ Select target player", "Defined$ You"),
            (LIFE, "Defined$ You", "Defined$ Opponent"), (LIFE, "LifeAmount$ 1", "LifeAmount$ X"),
            (LIFE, "SpellDescription$ You gain 1", "SpellDescription$ You gain 3"),
            (DAMAGE, "K:Haste", "K:Flying"), (DAMAGE, "ValidTgts$ Any", "ValidTgts$ Player"),
            (DAMAGE, "NumDmg$ 1", "NumDmg$ 2"), (DAMAGE, "PT:1/1", "PT:*/*"),
            (DAMAGE, "Oracle:Haste", "Oracle:Haste (Draw a card.)"),
            (DAMAGE, "Oracle:", "T:Mode$ Attacks\nOracle:"),
        ):
            with self.subTest(old=old, change=change):
                self.assertIn(old, script)
                self.assertIsNone(activated_family(script.replace(old, change)))

    def test_no_free_repeatable_activations(self):
        for cost, text in [("0", "{0}"), ("", ""), ("X", "{X}")]:
            with self.subTest(cost=cost):
                script = LIFE.replace("Cost$ 2 T |", f"Cost$ {cost} |").replace("{2}, {T}", text)
                self.assertIsNone(activated_family(script))


if __name__ == "__main__":
    unittest.main()
