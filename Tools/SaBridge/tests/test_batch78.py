import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import batch78
import batch79
from audit_printings import expected_layout


class ScopeBoundaries(unittest.TestCase):
    def test_review_needs_exact_reason_mapping_and_script(self):
        for name, entry in batch78.REVIEW.items():
            with self.subTest(card=name):
                row = dict(entry, name=name)
                self.assertTrue(batch78.reviewed(row))
                for changes in ({"name":name+"2"}, {"status":"load_error"},
                                {"script_sha256":"other"}, {"prints":dict(entry["prints"], other="outside_search")}):
                    self.assertFalse(batch78.reviewed({**row, **changes}))

    def test_prototype_scope(self):
        self.assertEqual(expected_layout("Rust Goliath","PLST/BRO-204",{}),"prototype")
        self.assertEqual(expected_layout("Rust Goliath","PLST/other",{}),"normal")
        self.assertEqual(expected_layout("Other","PLST/BRO-204",{}),"normal")
        self.assertEqual(expected_layout("Other","PLST/other",{"Other":"Back"}),"modal_dfc")

    def test_morph_requires_exact_printed_cost(self):
        script = """Name:Fixture
ManaCost:3 U
Types:Creature Bird
PT:1/2
K:Flying
K:Megamorph:1 U
Oracle:Flying\\nMegamorph {1}{U}"""
        self.assertEqual(batch79.profile(script)["ops"],[["Megamorph",1,0]])
        for text in ("Megamorph:U", "Morph:1 U", "Megamorph:1 U\nK:Ward:1",
                     "Megamorph:1 U\nA:AB$ Mana | Cost$ T | Produced$ G"):
            self.assertIsNone(batch79.profile(script.replace("Megamorph:1 U",text)))

    def test_mana_wording_is_independent_of_the_parser(self):
        head="Name:Fixture\nManaCost:1 R\nTypes:Creature Bird\nPT:1/2\n"
        ability="A:AB$ Mana | Cost$ T | Produced$ Any | Amount$ 2 | RestrictValid$ Spell.Artifact,Activated.Artifact | SpellDescription$ "
        def profile(text):
            oracle="Add "+text+". Spend this mana only to cast artifact spells or activate abilities of artifacts."
            return batch79.profile(head+ability+oracle+"\nOracle:{T}: "+oracle)
        self.assertEqual(profile("two mana of any one color")["ops"],[["Any",2,0]])
        self.assertIsNone(profile("two mana in any combination of colors"))
        self.assertIsNone(profile("one mana of any color"))

    def test_mixed_mana_needs_the_matching_restriction(self):
        oracle = ("Add two mana in any combination of colors. Spend this mana only to cast "
                  "Elemental spells or activate abilities of Elementals.")
        script = ("Name:Fixture\nManaCost:1 R\nTypes:Creature Elemental\nPT:1/1\n"
                  "A:AB$ Mana | Cost$ T | Produced$ Any | Amount$ 2 | RestrictValid$ "
                  "Spell.Elemental,Activated.Elemental | SpellDescription$ "+oracle+"\nOracle:{T}: "+oracle)
        self.assertTrue(batch79.profile(script)["mixed"])
        self.assertIsNone(batch79.profile(script.replace("Activated.Elemental","Activated")))
        self.assertIsNone(batch79.profile(script.replace("Amount$ 2","Amount$ 3")))
