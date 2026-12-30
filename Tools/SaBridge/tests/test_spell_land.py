from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import spell_land

SPELL = r"""Name:Vastwood Fortification
ManaCost:G
Types:Instant
A:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 1 | SpellDescription$ Put a +1/+1 counter on target creature.
AlternateMode:Modal
Oracle:Put a +1/+1 counter on target creature.
ALTERNATE
Name:Vastwood Thicket
ManaCost:no cost
Types:Land
R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplacementResult$ Updated | ReplaceWith$ ETBTapped | Description$ This land enters tapped.
SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True
A:AB$ Mana | Cost$ T | Produced$ G | SpellDescription$ Add {G}.
Oracle:This land enters tapped.\n{T}: Add {G}."""


class SpellLandTests(unittest.TestCase):
    def test_both_faces_required(self):
        profile=spell_land.profile(SPELL)
        self.assertEqual(profile["landFace"],dict(name="Vastwood Thicket",life=0,color="G"))
        self.assertEqual(profile["ops"],[["PutCounter",1,1]])
        for old,new in [("AlternateMode:Modal","AlternateMode:Transform"),
                        ("Produced$ G","Produced$ R"),("DB$ Tap","DB$ Untap"),
                        ("Types:Land","Types:Creature"),("A:SP$ PutCounter","A:SP$ Draw"),
                        ("Name:Vastwood Thicket","Name:Vastwood Fortification")]:
            with self.subTest(field=old):
                self.assertIsNone(spell_land.profile(SPELL.replace(old,new)))

    def test_dual_back_requires_matching_production_and_review(self):
        import catalog
        dual = SPELL.replace("Produced$ G", "Produced$ Combo G W").replace(
            "Add {G}.", "Add {G} or {W}.")
        self.assertIsNone(catalog.modal_land(dual))
        self.assertEqual(catalog.modal_land(dual, reviewed_front=True)[1:],
                         ("Vastwood Thicket", False, 0))
        for invalid in (dual.replace("Combo G W", "Combo W G"),
                        dual.replace(" G W ", " G G ").replace("{W}", "{G}"),
                        dual.replace("or {W}", "and {W}"),
                        dual.replace("Cost$ T", "Cost$ T PayLife<1>"),
                        dual.replace("Add {G} or {W}", "Add {G}", 1)):
            self.assertIsNone(catalog.modal_land(invalid, reviewed_front=True))

    def test_only_rogue_uses_duel_graveyard_count(self):
        import catalog
        predicate = "IsPresent$ Player.Opponent+HasCardsInGraveyard_Card_GE8 | PresentCompare$ GE1"
        source = "Name:Blackbloom Rogue\nS:" + predicate
        self.assertIn("Card.OppOwn | PresentZone$ Graveyard | PresentCompare$ GE8",
                      catalog.duel_script(source))
        other = source.replace("Blackbloom Rogue", "Other")
        self.assertEqual(catalog.duel_script(other), other)
        with self.assertRaises(ValueError):
            catalog.duel_script(source.replace("GE8", "GE9"))

    def test_no_blanket_layout_override(self):
        row=dict(name="Vastwood Fortification",status="mapping_review",prints={"ZNR/216":"other_layout"})
        self.assertTrue(spell_land.reviewed(row))
        self.assertFalse(spell_land.reviewed(dict(row,name="Unreviewed")))
        self.assertFalse(spell_land.reviewed(dict(row,prints={})))
        self.assertFalse(spell_land.reviewed(dict(row,prints={"ZNR/216":"outside_search"})))
