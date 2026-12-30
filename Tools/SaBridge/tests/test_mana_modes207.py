import unittest

from catalog import mana_metadata


class ManaModeRiskTests(unittest.TestCase):
    free = "A:AB$ Mana | Cost$ T | Produced$ C"
    paid = "A:AB$ Mana | Cost$ T PayLife<1> | Produced$ Any"
    other = "A:AB$ Token | Cost$ T | TokenScript$ c_a_blood_draw"

    def test_mana_index_ignores_nonmana_abilities(self):
        self.assertEqual(mana_metadata([self.free, self.other, self.paid]),
                         ("None", "Some(ManaRisk::PayLifeModes(&[1]))"))
        self.assertEqual(mana_metadata([self.paid, self.free, self.other, self.paid]),
                         ("None", "Some(ManaRisk::PayLifeModes(&[0, 2]))"))

    def test_uniform_sources_keep_catalog_representation(self):
        self.assertEqual(mana_metadata([self.free, self.other]), ("None", "None"))
        for modes in ([self.paid], [self.paid, self.paid]):
            self.assertEqual(mana_metadata(modes), ("None", "Some(ManaRisk::PayLife)"))

    def test_mixed_risks_cannot_overwrite_each_other(self):
        painful = self.free + " | SubAbility$ Pain"
        damage = "SVar:Pain:DB$ DealDamage | NumDmg$ 2"
        for modes in ([self.paid, painful], [painful, self.paid]):
            with self.assertRaises(ValueError):
                mana_metadata([*modes, damage])
