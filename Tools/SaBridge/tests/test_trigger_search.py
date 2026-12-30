from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from trigger_search import entry_search
from migration import features, missing_mechanic_cases


RULE = ("When this creature enters, you may search your library for a basic land card, "
        "reveal it, put it into your hand, then shuffle.")
SCRIPT = f"""Name:Example
ManaCost:1 G
Types:Creature Elf
PT:1/1
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | OptionalDecider$ You | Execute$ TrigSearch | TriggerDescription$ {RULE}
SVar:TrigSearch:DB$ ChangeZone | Origin$ Library | Destination$ Hand | ChangeType$ Land.Basic | ChangeNum$ 1
Oracle:{RULE}"""


class EntrySearchGuard(unittest.TestCase):
    def test_public_search_only(self):
        script, rule = entry_search(SCRIPT)
        self.assertTrue(rule.startswith("你可以从你的牌库中搜寻一张基本地牌"))
        self.assertIn("ChangeNum$ 1 | Reveal$ True | Shuffle$ True", script)
        self.assertEqual(entry_search(script), (script, rule))
        mandatory = SCRIPT.replace("OptionalDecider$ You | ", "").replace("you may ", "")
        self.assertEqual(entry_search(mandatory)[1], rule[3:])
        for old, new in (("Land.Basic", "Land"), ("Land.Basic", "Land.Basic,Island"),
                         ("ChangeNum$ 1", "ChangeNum$ 2"), ("1\nOracle", "1 | Reveal$ False\nOracle"),
                         ("OptionalDecider$ You | ", ""), ("Card.Self", "Creature.YouCtrl"),
                         ("reveal it, ", ""), ("Hand", "Battlefield"), ("Library", "Graveyard"),
                         ("1\nOracle", "1 | SubAbility$ DBGain\nOracle")):
            with self.subTest(change=new):
                self.assertIsNone(entry_search(SCRIPT.replace(old, new)))

    def test_land_fetch_not_entry_search_evidence(self):
        row = dict(name="Example", status="active", features=features(SCRIPT),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion",
                          "catalog_search::every_land_search_pays_filters_moves_and_shuffles"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_search::entry_search_to_hand")
