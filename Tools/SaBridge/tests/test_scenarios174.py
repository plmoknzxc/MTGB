import unittest
from catalog import mana_metadata
from scenarios171 import CASES


class ManaFollowupTests(unittest.TestCase):
    def test_linked_mana_metadata(self):
        skip = "SVar:Skip:DB$ Pump | Defined$ Self | KW$ HIDDEN This card doesn't untap during your next untap step."
        damage = "SVar:Risk:DB$ DealDamage | NumDmg$ 2"
        mana = "A:AB$ Mana | Cost$ T | Produced$ U | SubAbility$ "
        # An unrelated damage ability must not be attributed to the land.
        for tail in ("", " | Duration$ Permanent"):
            self.assertEqual(mana_metadata([mana+"Skip",skip+tail,damage]), ("None","None"))
            self.assertEqual(mana_metadata([mana+"Skip",mana+"Risk",skip+tail,damage]),
                             ("None","Some(ManaRisk::Damage { ability: 1, amount: 2 })"))

    def test_fail_closed_for_missing_or_ambiguous_link(self):
        mana = "A:AB$ Mana | Cost$ T | Produced$ U | SubAbility$ A"
        damage = "SVar:A:DB$ DealDamage | NumDmg$ 2"
        for lines in ([mana], [mana,damage,damage]):
            with self.assertRaises(ValueError):
                mana_metadata(lines)

    def test_colored_and_colorless_paths_are_both_required(self):
        for name, pair in {"Cinder Marsh":"BR", "Tranquil Garden":"GW",
                           "Mogg Hollows":"RG","Rootwater Depths":"UB","Thalakos Lowlands":"WU",
                           "Vec Townships":"GW","Lantern-Lit Graveyard":"BR",
                           "Waterveil Cavern":"UB","Cloudcrest Lake":"WU","Pinecrest Ridge":"RG"}.items():
            self.assertEqual(CASES[name][1], ["mana:s:C,normal", "mana:s:"+pair+",skip"])
