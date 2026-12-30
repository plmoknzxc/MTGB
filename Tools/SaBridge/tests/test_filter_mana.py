from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import safe_family
from migration import features, missing_mechanic_cases


FILTER = """Name:Trial
ManaCost:2
Types:Artifact
A:AB$ Mana | Cost$ 1 T | Produced$ W U | SpellDescription$ Add {W}{U}.
Oracle:{1}, {T}: Add {W}{U}."""


class FilterManaGuard(unittest.TestCase):
    def test_payment_and_fixed_pair(self):
        self.assertTrue(safe_family(FILTER))
        self.assertTrue(safe_family(FILTER.replace("ManaCost:2\nTypes:Artifact", "ManaCost:no cost\nTypes:Land")))
        for old, new in (("1 T", "T"), ("1 T", "2 T"), ("{1}, ", ""),
                         ("W U", "Combo W U"), ("W U", "B U"), ("W U", "W U | Amount$ 2"),
                         ("{W}{U}", "{W} or {U}"), ("{W}{U}", "{W}")):
            with self.subTest(change=new):
                self.assertFalse(safe_family(FILTER.replace(old, new)))

    def test_filter_needs_automatic_payment_case(self):
        row = dict(name="Trial", status="active", features=features(FILTER),
                   cases=["catalog_lands::every_source_enters_and_produces_exact_printed_mana"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_lands::filters_need_external_mana_and_pay_colored_costs")
