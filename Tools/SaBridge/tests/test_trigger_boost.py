from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import PUMP_KW
from migration import features, missing_mechanic_cases
from trigger_boost import trigger_boost


BASE = "Name:Trial\nManaCost:R\nTypes:Creature Human\nPT:1/1\n"
PROWESS = BASE + "K:Haste\nK:Prowess\nOracle:Haste\\nProwess"
RULE = "Landfall — Whenever a land you control enters, this creature gets +2/+0 and gains flying until end of turn."
LANDFALL = BASE + f"""T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Land.YouCtrl | TriggerZones$ Battlefield | Execute$ Boost | TriggerDescription$ {RULE}
SVar:Boost:DB$ Pump | Defined$ Self | NumAtt$ +2 | KW$ Flying
Oracle:{RULE}"""


class TriggerBoostTests(unittest.TestCase):
    def test_prowess_with_second_trigger(self):
        rule = "Whenever you cast a noncreature spell, this creature gains lifelink until end of turn."
        script = BASE + f"""K:Prowess
T:Mode$ SpellCast | ValidCard$ Card.nonCreature | ValidActivatingPlayer$ You | TriggerZones$ Battlefield | Execute$ Life | TriggerDescription$ {rule}
SVar:Life:DB$ Pump | Defined$ Self | KW$ Lifelink
Oracle:Prowess\\n{rule}"""
        self.assertEqual(trigger_boost(script, PUMP_KW), "直到回合结束，此生物获得系命异能。")
        for old, new in [("Oracle:Prowess", "Oracle:Flying"), ("KW$ Lifelink", "KW$ Flying"),
                         ("K:Prowess", "K:Prowess\nK:Prowess"), ("Player$ You", "Player$ Opponent"),
                         ("Execute$ Life", "Execute$ Life | OptionalDecider$ You")]:
            with self.subTest(change=new):
                self.assertIsNone(trigger_boost(script.replace(old, new), PUMP_KW))

    def test_timing_subject_and_duration(self):
        self.assertEqual(trigger_boost(LANDFALL, PUMP_KW), "直到回合结束，此生物得+2/+0且获得飞行异能。")
        for old, new in [
            ("Land.YouCtrl", "Land.OppCtrl"), ("Origin$ Any", "Origin$ Graveyard"),
            ("Execute$ Boost", "Execute$ Extra"), ("TriggerZones$ Battlefield", "TriggerZones$ Hand"),
            ("Execute$", "OptionalDecider$ You | Execute$"), ("Self", "Targeted"),
            ("+2 | KW", "+3 | KW"), ("Flying", "First Strike"),
            ("until end of turn", "until your next turn"), ("Oracle:", "Oracle:Defender\\n"),
            ("KW$ Flying", "KW$ Flying | NumAtt$ +2"), ("KW$ Flying", "KW$ Flying | Permanent$ True"),
        ]:
            with self.subTest(change=new):
                self.assertIsNone(trigger_boost(LANDFALL.replace(old, new), PUMP_KW))

    def test_prowess_with_no_unchecked_second_trigger(self):
        self.assertEqual(trigger_boost(PROWESS, PUMP_KW), "直到回合结束，此生物得+1/+1。")
        for extra in ["K:Prowess", "K:Ward:2", "T:Mode$ SpellCast", "SVar:X:DB$ Draw", "K:Haste"]:
            self.assertIsNone(trigger_boost(PROWESS.replace("K:Prowess", extra + "\nK:Prowess"), PUMP_KW))
        self.assertIsNone(trigger_boost(PROWESS + "\\nFlying", PUMP_KW))

    def test_combat_or_counter_tests_cannot_replace_trigger(self):
        for text in (PROWESS, LANDFALL):
            row = dict(name="Trial", status="active", features=features(text),
                       cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion",
                              "catalog_growth::only_the_printed_event_grows_the_source"])
            case, = missing_mechanic_cases([row])
            self.assertEqual(case["case"], "catalog_trigger_boost::printed_trigger_and_cleanup")
