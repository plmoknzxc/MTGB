import hashlib
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))
import review_groups
import review_probe
import scenarios171
from variant_paths import propose


def fixture(rules, abilities):
    return "Name:Example\nManaCost:1 R\nTypes:Instant\n" + abilities + "\nOracle:" + rules + "\n"


class Batch178(unittest.TestCase):
    def test_interaction_probes_are_independent(self):
        helpers = ("Mana Confluence|Mox Ruby|Mox Sapphire|Memnite|Expedition Envoy|Flying Men|"
                   "Raging Goblin|Llanowar Elves|Lantern Kami|Island|Consider|Arc Runner|Bone Saw|"
                   "Runeclaw Bear|Glorious Anthem|Ornithopter|Shock|Murder|Holy Day|Giant Growth")
        mapping = {str(i): n for i,n in enumerate(helpers.split("|"))}
        mapping["A"] = "Example"
        decks = set()
        for field in ("keyword Storm", "keyword Delve", "keyword Rebound"):
            row = {"英文名": "Example", "匹配字段": field}
            deck = review_probe.stress_table(row, "A", mapping)
            decks.add(deck)
            self.assertEqual(deck.count("main A "), 1)
            for side in ["1", "2"]:
                self.assertEqual(sum(int(s.split()[3]) for s in deck.splitlines() if s.startswith(side)), 60)
        self.assertEqual(len(decks), 3)
        with self.assertRaises(ValueError):
            review_probe.stress_table(row, "0", mapping)
        with self.assertRaises(ValueError):
            review_probe.diagnose(None, None, None, None, 1, False, retry=True, stress=True)

    def test_cohort(self):
        cases = json.loads((HERE / "scenarios178.json").read_bytes())
        self.assertEqual(len(cases), 65)
        self.assertEqual(len(scenarios171.VARIANT_CASES), 26)
        for name, (digest, paths) in cases.items():
            self.assertRegex(digest, "^[a-f0-9]{64}$")
            self.assertEqual(len(paths), len(set(paths)))
            self.assertEqual([digest, paths], scenarios171.CASES[name])
            if paths[0].startswith("mode"):
                self.assertEqual([s.split(":")[0] for s in paths], ["mode0", "mode1"])
            with self.assertRaisesRegex(ValueError, "Stale"):
                scenarios171.profile("Name:" + name + "\n")

    def test_modal_options_are_ordered(self):
        rules = r"Choose one —\n• Example deals 4 damage to target creature with flying.\n• Destroy target artifact."
        ability = "A:SP$ Charm | Choices$ DBDamage,DBDestroy"
        script = fixture(rules, ability)
        paths = ["mode0:fly:dmg4", "mode1:artifact:destroy"]
        self.assertEqual(review_groups.suggest_paths(script), paths)
        self.assertIsNone(propose(fixture(rules, ability.replace("DBDamage,DBDestroy", "DBDestroy,DBDamage"))))
        self.assertIsNone(propose(fixture(rules + r"\n• Draw a card.", ability)))
        case = [hashlib.sha256(script.encode()).hexdigest(), paths]
        with patch.dict(scenarios171.CASES, {"Example": case}), \
                patch.object(scenarios171, "VARIANT_CASES", {"Example"}), \
                patch("modular.localized", return_value={"Example": r"选择一项～\n•造成4点伤害。"}):
            with self.assertRaisesRegex(ValueError, "localized modes"):
                scenarios171.profile(script)
            case[1] = paths[:1]
            with self.assertRaisesRegex(ValueError, "Incomplete cast variants"):
                scenarios171.profile(script)

    def test_alternative_costs_never_collapse(self):
        for printed, keyword, prefix in (("Jump-start", "Jump-start", "jump"),
                                         ("Retrace", "Retrace", "retrace"),
                                         ("Buyback {3}", "Buyback:3", "buy")):
            script = fixture(r"Draw a card.\n" + printed, "K:" + keyword + "\nA:SP$ Draw")
            self.assertEqual(propose(script), [prefix + ":s:draw1"])
            self.assertIsNone(propose(script.replace("K:", "K:Convoke\nK:")))
            self.assertIsNone(propose(script.replace("Draw a card.", "Draw a card. Discard a card.")))
            self.assertIsNone(propose(script.replace("A:SP$", "T:Mode$ ChangesZone\nA:SP$")))

    def test_do_not_reduce_a_copy_or_graveyard_target_to_a_single_body(self):
        self.assertIsNone(propose(fixture(r"Create a token that's a copy of target creature you control.\nJump-start",
                                         "K:Jump-start\nA:SP$ CopyPermanent")))
        self.assertIsNone(propose(fixture(r"Buyback {3}\nReturn target creature card from your graveyard to your hand.",
                                         "K:Buyback:3\nA:SP$ ChangeZone")))


if __name__ == "__main__":
    unittest.main()
