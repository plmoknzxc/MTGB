import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target_chain import profile


class CostAndScopeTests(unittest.TestCase):
    def test_discard_cost_is_not_random_or_a_resolution_effect(self):
        script = """Name:Tireless Tribe
ManaCost:W
Types:Creature Human Nomad
PT:1/1
A:AB$ Pump | Cost$ Discard<1/Card> | Defined$ Self | NumDef$ +4 | SpellDescription$ This creature gets +0/+4 until end of turn.
Oracle:Discard a card: This creature gets +0/+4 until end of turn."""
        spec = profile(script)
        self.assertEqual((spec["payment"], spec["cost"]), ("Discard<1/Card>", "弃一张牌"))
        for wrong in ("Discard<1/Random>", "Discard<2/Card>", "Sac<1/Creature>", "PayLife<1>"):
            self.assertIsNone(profile(script.replace("Discard<1/Card>", wrong)))

    def test_sorcery_restriction_matches_printed_text(self):
        script = """Name:Defiant Salvager
ManaCost:2 B
Types:Creature Aetherborn Artificer
PT:2/2
A:AB$ PutCounter | Cost$ Sac<1/Artifact;Creature/artifact or creature> | CounterType$ P1P1 | CounterNum$ 1 | SorcerySpeed$ True | SpellDescription$ Put a +1/+1 counter on this creature.
Oracle:Sacrifice an artifact or creature: Put a +1/+1 counter on this creature. Activate only as a sorcery."""
        self.assertTrue(profile(script)["sorcery"])
        self.assertIsNone(profile(script.replace("SorcerySpeed$ True | ", "")))
        self.assertIsNone(profile(script.replace(" Activate only as a sorcery.", "")))
        self.assertIsNone(profile(script.replace("SorcerySpeed", "ActivationLimit")))

    def test_targets_are_not_interchangeable(self):
        script = """Name:Lava Spike
ManaCost:R
Types:Sorcery Arcane
A:SP$ DealDamage | ValidTgts$ Player,Planeswalker | NumDmg$ 3 | SpellDescription$ CARDNAME deals 3 damage to target player or planeswalker.
Oracle:Lava Spike deals 3 damage to target player or planeswalker."""
        self.assertEqual(profile(script)["target"], "Player,Planeswalker")
        for wrong in ("Any", "Opponent,Planeswalker", "Player", "Creature,Planeswalker"):
            self.assertIsNone(profile(script.replace("Player,Planeswalker", wrong)))

    def test_team_counters(self):
        script = """Name:Inspiring Roar
ManaCost:3 W
Types:Sorcery
A:SP$ PutCounterAll | ValidCards$ Creature.YouCtrl | CounterType$ P1P1 | CounterNum$ 1 | SpellDescription$ Put a +1/+1 counter on each creature you control.
Oracle:Put a +1/+1 counter on each creature you control."""
        self.assertEqual(profile(script)["target"], "Group:Creature.YouCtrl")
        for wrong in ("Creature", "Creature.Other+YouCtrl", "Creature.OppCtrl", "Creature.YouCtrl+attacking"):
            self.assertIsNone(profile(script.replace("Creature.YouCtrl", wrong)))
