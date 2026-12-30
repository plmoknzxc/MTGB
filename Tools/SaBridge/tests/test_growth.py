from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from growth import growth_trigger
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Test Cat
ManaCost:1 W
Types:Creature Cat
PT:2/2
T:Mode$ LifeGained | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ Grow | TriggerDescription$ Whenever you gain life, put a +1/+1 counter on this creature.
SVar:Grow:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1
Oracle:Whenever you gain life, put a +1/+1 counter on this creature."""


class GrowthTests(unittest.TestCase):
    def test_only_mandatory_and_exact_self_growth(self):
        self.assertEqual(growth_trigger(SCRIPT), "在此生物上放置1个+1/+1指示物。")
        for before, after in [
                ("LifeGained", "LifeLost"), ("ValidPlayer$ You", "ValidPlayer$ Opponent"),
                ("TriggerZones$ Battlefield", "TriggerZones$ Graveyard"),
                ("Execute$", "OptionalDecider$ You | Execute$"), ("Execute$ Grow", "Execute$ Other"),
                ("PT:2/2", "PT:2/2\nK:Flying"), ("Defined$ Self", "ValidTgts$ Creature"),
                ("CounterNum$ 1", "CounterNum$ 2"), ("CounterNum$ 1", "CounterNum$ 1 | SubAbility$ Next"),
                ("P1P1", "M1M1"), ("Oracle:Whenever", "Oracle:Once each turn, whenever")]:
            with self.subTest(change=after):
                self.assertIsNone(growth_trigger(SCRIPT.replace(before, after)))

    def test_combat_does_not_prove_the_trigger(self):
        row = dict(name="Test Cat", status="active", features=features(SCRIPT),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_growth::only_the_printed_event_grows_the_source")
