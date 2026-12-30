from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import brook_profiles
import catalog


class BrookTests(unittest.TestCase):
    def test_firewalker_restriction_is_not_opponent_only(self):
        script = "Name:Suq'Ata Firewalker\nK:Hexproof:Red\nA:AB$ DealDamage\n"
        self.assertEqual(catalog.duel_script(script),
                         script.replace("K:Hexproof:Red", "S:Mode$ CantTarget | ValidTarget$ Card.Self | ValidSource$ Card.Red"))
        regular = script.replace("Suq'Ata Firewalker", "Other creature")
        self.assertEqual(catalog.duel_script(regular), regular)
        with self.assertRaises(ValueError):
            catalog.duel_script(script.replace("Red", "Green"))

    def test_brook_printing_and_localized_label(self):
        card = brook_profiles.cases()["Charge the Sanctum"]
        self.assertEqual((card["key"], card["zh"]), ("FRA/125", "奔袭圣所"))
        data = (catalog.ASSETS / "CardTranslations/zh-CN.txt").read_text(encoding="utf-8-sig")
        rows = [line.split("|") for line in data.splitlines() if line.startswith("Charge the Sanctum|")]
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0][1:3], [card["zh"], "瞬间"])
        self.assertIn("先攻", rows[0][3])
