"""Screening regressions. The engine and wire suites check actual gameplay."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from land_mana import normalize, profile


RESTRICTED = r"""Name:Ancient Ziggurat
ManaCost:no cost
Types:Land
A:AB$ Mana | Cost$ T | Produced$ Any | RestrictValid$ Spell.Creature | SpellDescription$ Add one mana of any color. Spend this mana only to cast a creature spell.
Oracle:{T}: Add one mana of any color. Spend this mana only to cast a creature spell."""

FILTER = r"""Name:Twilight Mire
ManaCost:no cost
Types:Land
A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}.
A:AB$ Mana | Cost$ BG T | Produced$ B B | SpellDescription$ Add {B}{B}, {B}{G}, or {G}{G}.
A:AB$ Mana | Cost$ BG T | Produced$ B G | SpellDescription$ Add {B}{B}, {B}{G}, or {G}{G}.
A:AB$ Mana | Cost$ BG T | Produced$ G G | SpellDescription$ Add {B}{B}, {B}{G}, or {G}{G}.
Oracle:{T}: Add {C}.\n{B/G}, {T}: Add {B}{B}, {B}{G}, or {G}{G}."""


class LandManaTest(unittest.TestCase):
    def test_require_exact_restriction(self):
        self.assertEqual(profile(RESTRICTED)["cost"], "creature")
        for old, new in [
            ("Spell.Creature", "Spell.Artifact"),
            (" | RestrictValid$ Spell.Creature", ""),
            ("Cost$ T", "Cost$ T PayLife<1>"),
            ("Produced$ Any", "Produced$ C"),
            ("Types:Land", "Types:Land Creature"),
            ("Oracle:", "T:Mode$ ChangesZone\nOracle:"),
            ("Oracle:", "Oracle:This land enters tapped.\\n"),
        ]:
            with self.subTest(change=old):
                self.assertIsNone(profile(RESTRICTED.replace(old, new)))

    def test_fold_only_the_complete_triplet(self):
        self.assertEqual(profile(FILTER)["modes"][1][:3], ["BB/BG/GG", 1, "hybrid"])
        self.assertEqual(profile(FILTER), profile(normalize(FILTER)))
        for old, new in [
            ("Produced$ B G", "Produced$ G G"),
            ("BG T | Produced$ B B", "1 T | Produced$ B B"),
            ("{B/G}", "{B/U}"),
        ]:
            self.assertIsNone(profile(FILTER.replace(old, new)))

    def test_charge_cost_needs_the_matching_entry(self):
        land = r"""Name:Test Ice Bridge
ManaCost:no cost
Types:Land
R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ ETBCounters | ReplacementResult$ Updated | Description$ This land enters with a charge counter on it.
SVar:ETBCounters:DB$ PutCounter | Defined$ Self | CounterType$ CHARGE | CounterNum$ 1 | ETB$ True
A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}.
A:AB$ Mana | Cost$ T SubCounter<1/CHARGE> | Produced$ Any | SpellDescription$ Add one mana of any color.
Oracle:This land enters with a charge counter on it.\n{T}: Add {C}.\n{T}, Remove a charge counter from this land: Add one mana of any color."""
        self.assertEqual(profile(land)["cost"], "tap,charge")
        self.assertIsNone(profile(land.replace("CounterNum$ 1","CounterNum$ 2")))
        self.assertIsNone(profile(land.replace("1/CHARGE","1/AGE")))
        self.assertIsNone(profile(land.replace(" SubCounter<1/CHARGE>", "")))

    def test_indestructible_must_match_both_text_and_type(self):
        land = r"""Name:Test Bridge
ManaCost:no cost
Types:Artifact Land
K:Indestructible
A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}.
Oracle:Indestructible\n{T}: Add {C}."""
        self.assertEqual(profile(land)["target"], "citadel")
        self.assertIsNone(profile(land.replace("Artifact Land","Land")))
        self.assertIsNone(profile(land.replace("K:Indestructible\n","")))
        self.assertIsNone(profile(land.replace("K:Indestructible","K:Hexproof")))

    def test_missing_entry_effect_is_not_a_land(self):
        self.assertIsNone(profile("Name:Truncated\nManaCost:no cost\nTypes:Land\n"
                                  "R:ReplaceWith$ LandTapped\nOracle:This land enters tapped."))
