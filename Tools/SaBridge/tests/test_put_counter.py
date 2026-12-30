from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import put_counter_family, targeted_entry
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Trial
ManaCost:4
Types:Artifact
A:AB$ PutCounter | Cost$ 4 T | ValidTgts$ Creature | CounterType$ M1M1 | CounterNum$ 1 | SpellDescription$ Put a -1/-1 counter on target creature.
Oracle:{4}, {T}: Put a -1/-1 counter on target creature."""
EFFECT = "PutCounter | ValidTgts$ Creature.YouCtrl+Other | CounterType$ P1P1 | CounterNum$ 1"
RULE = "When this creature enters, put a +1/+1 counter on another target creature you control."


class PutCounterTests(unittest.TestCase):
    def test_only_admit_exact_costs_and_rules(self):
        self.assertEqual(put_counter_family(SCRIPT),
                         ("在目标生物上放置1个-1/-1指示物。", True, [-1, -1], "{4}{T}", False))
        for before, after in [
                ("4 T", "4"), ("4 T", "T T"), ("4 T", "4 T | Cost$ 4 T"),
                (" | Cost$ 4 T", ""), ("{4}", "{5}"), ("M1M1", "P1P1"),
                ("Creature", "Creature.YouCtrl"), ("CounterNum$ 1", "CounterNum$ X"),
                ("CounterNum$ 1", "CounterNum$ 2"), ("SpellDescription$", "SubAbility$ Next | SpellDescription$"),
                ("A:AB", "K:Indestructible\nA:AB"), ("A:AB", "A:SP")]:
            with self.subTest(change=after):
                self.assertIsNone(put_counter_family(SCRIPT.replace(before, after)))

    def test_another_is_not_optional(self):
        self.assertIn("另一个", targeted_entry(EFFECT, RULE))
        self.assertIsNone(targeted_entry(EFFECT.replace("+Other", ""), RULE))
        self.assertIsNone(targeted_entry(EFFECT + " | DividedAsYouChoose$ True", RULE))
        self.assertIsNone(targeted_entry(EFFECT, RULE.replace("put", "you may put")))

    def test_require_independent_case_for_each_path(self):
        entry = ("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self "
                 "| Execute$ Test\nSVar:Test:DB$ " + EFFECT)
        for script, case in [(SCRIPT, "catalog_pump::permanent_counters"),
                             ("A:SP$ " + EFFECT, "catalog_pump::permanent_counters"),
                             ("A:SP$ PutCounter | Defined$ You | CounterType$ ENERGY | CounterNum$ X",
                              "catalog_variable::pay_energy_including_zero_and_prior_counters"),
                             (entry, "catalog_trigger_targets::check_every_targeted_entry")]:
            row = dict(name="Trial", status="active", features=features(script),
                       cases=["catalog_pump::every_temporary_modifier"])
            self.assertTrue(list(missing_mechanic_cases([row])))
            row["cases"].append(case)
            self.assertFalse(list(missing_mechanic_cases([row])))
