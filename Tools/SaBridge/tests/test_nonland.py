import unittest

from batch76 import profile
from audit_nonland import eligible


class NonlandGate(unittest.TestCase):
    def test_costed_mana_requires_reviewed_source(self):
        from complex_mana import profile, MODES, SCOPE
        self.assertEqual(len(SCOPE),213)
        self.assertTrue(MODES.keys() <= SCOPE.keys())
        for name in MODES:
            self.assertIsNone(profile("Name:"+name+"\nA:AB$ Mana | Cost$ T | Produced$ Any"))
        self.assertNotIn("Cogwork Librarian",SCOPE)

    def test_interaction_profiles_are_bound_to_complete_script_hashes(self):
        import branches105, mix104
        from complex_mana import SCOPE
        self.assertTrue(set(branches105.TAGS).isdisjoint(mix104.TAGS))
        for module in (branches105,mix104):
            for name in module.TAGS:
                with self.subTest(name=name):
                    self.assertIn(name,SCOPE)
                    self.assertIsNone(module.profile(f"Name:{name}\nManaCost:0\nTypes:Artifact\nK:Flying"))

    def test_grave_copy_requires_matching_cost_and_abilities(self):
        from lifecycle import profile as lifecycle
        from mechanism_reuse import CASES
        base=("Name:Trial\nManaCost:W\nTypes:Creature Cat\nPT:1/1\n"
              "K:Lifelink\nK:Embalm:W\nOracle:Lifelink\\nEmbalm {W}")
        self.assertEqual(lifecycle(base,CASES)["target"],"Embalm")
        for bad in ("K:Eternalize:W","K:Embalm:2 W","K:Embalm:W\nK:Eternalize:W","K:Embalm:W\nA:AB$ Mana"):
            self.assertIsNone(lifecycle(base.replace("K:Embalm:W",bad),CASES))
        self.assertIsNone(lifecycle(base.replace("Lifelink\\n","Trample\\n"),CASES))

    def test_dual_landcycling_checks_both_types_and_costs(self):
        from lifecycle import profile as lifecycle
        from mechanism_reuse import CASES
        base=("Name:Trial\nManaCost:4 R G\nTypes:Creature Beast\nPT:6/3\n"
              "K:TypeCycling:Mountain:2\nK:TypeCycling:Forest:2\n"
              "Oracle:Mountaincycling {2}, forestcycling {2}")
        self.assertEqual(lifecycle(base,CASES)["landcycle"],[["Mountain","2"],["Forest","2"]])
        for invalid in ("Forest:1 G","Mountain:2","Forest:2:Swampcycling {2}","Artifact:2"):
            self.assertIsNone(lifecycle(base.replace("Forest:2",invalid),CASES))
        self.assertIsNone(lifecycle(base.replace("forestcycling","swampcycling"),CASES))

    def test_upkeep_cannot_be_inferred_from_the_keyword_alone(self):
        base = "Name:Trial\nManaCost:1 G\nTypes:Creature Insect\nPT:2/4\nK:Echo:1 G\nOracle:Echo {1}{G}"
        self.assertEqual(profile(base)["cost"],"1 G")
        self.assertIsNone(profile(base.replace("Echo:1 G", "Echo:2 G")))
        self.assertIsNone(profile(base.replace("Echo:1 G", "Echo:Discard<1/Card>")))
        self.assertIsNone(profile(base.replace("K:Echo", "K:Banding\nK:Echo")))
        self.assertEqual(profile(base.replace("Echo","Cumulative upkeep"))["target"],"Cumulative")

    def test_extra_restriction_requires_its_own_fixture(self):
        base = ("Name:Trial\nManaCost:2\nTypes:Artifact\n"
                "A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}.\n"
                "Oracle:{T}: Add {C}.")
        self.assertEqual(profile(base)["target"],"Mana")
        restricted = base.replace("SpellDescription$", "RestrictValid$ Spell.Creature | SpellDescription$")
        self.assertTrue(eligible(restricted))
        self.assertIsNone(profile(restricted))
        self.assertIsNone(profile(base.replace("Produced$ C", "Produced$ R")))
        self.assertIsNone(profile(base.replace("Cost$ T", "Cost$ T Sac<1/Artifact>")))
        self.assertIsNone(profile(base.replace("Oracle:", "K:Crew:2\nOracle:")))

    def test_no_inference_from_a_cast_or_keyword_alone(self):
        base = "Name:Trial\nManaCost:2 R\nTypes:Creature Devil\nPT:2/2\nK:Riot\nOracle:Riot"
        self.assertEqual(profile(base)["target"],"Riot")
        self.assertIsNone(profile(base.replace("Oracle:Riot", "Oracle:Haste")))
        self.assertIsNone(profile(base.replace("K:Riot", "K:Riot\nK:Modular:2")))
        self.assertFalse(eligible(base+"\nALTERNATE\nTypes:Land"))
        self.assertFalse(eligible(base+"\nT:Mode$ ChangesZone"))
        self.assertFalse(eligible("Name:Trial\nTypes:Land"))
        self.assertTrue(eligible("Name:Draft\nTypes:Artifact\nOracle:Draft this card face up."))
        self.assertIsNone(profile("Name:Draft\nTypes:Artifact\nOracle:Draft this card face up."))
