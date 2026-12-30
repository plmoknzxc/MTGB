import hashlib
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))
import migration
import review_interactions
import review_groups
import scenarios171
import transition_paths
import zone_corrections


def instant(keyword, effect, rule):
    return ("Name:Test\nManaCost:R\nTypes:Instant\nK:" + keyword
            + "\nA:SP$ " + effect + "\nOracle:" + rule + r"\n" + keyword + "\n")


class Transitions(unittest.TestCase):
    def test_paths_are_frozen_and_only_for_admitted_cards(self):
        wave = json.loads((HERE / "scenarios179.json").read_bytes())
        self.assertEqual(len(wave), 50)
        for name, (digest, paths) in wave.items():
            self.assertEqual([digest, paths], scenarios171.CASES[name])
            self.assertEqual(len(paths), len(set(paths)))
            with self.assertRaisesRegex(ValueError, "Stale"):
                scenarios171.profile("Name:" + name + "\n")
        for name in ("Wormfang Newt", "Wormfang Turtle", "Prying Questions"):
            before, after = zone_corrections.PATCHES[name]
            self.assertNotEqual(before, after)
            self.assertEqual(before, wave[name][0])
            with self.assertRaisesRegex(ValueError, "updated source"):
                zone_corrections.corrected(name, "unreviewed script")

    def test_choose_copy_target_or_offer_next_turn(self):
        for keyword, n, expected in [("Storm", 1, "storm:b:burn"), ("Rebound", 2, "rebound:b:burn")]:
            text = instant(keyword, f"DealDamage | ValidTgts$ Any | NumDmg$ {n}",
                           f"Test deals {n} damage to any target.")
            self.assertEqual(review_groups.suggest_paths(text), [expected])
            self.assertIsNone(scenarios171.profile(text))
            for changed in (text.replace(f"{n} damage", "4 damage"),
                            text.replace("Types:Instant", "Types:Enchantment Aura"),
                            text.replace("A:SP", "K:Flash\nA:SP"),
                            text.replace("ValidTgts$", "Cost$ Sac<1/Creature> | ValidTgts$"),
                            text.replace("Oracle:", "SVar:Extra:DB$ Draw\nOracle:"),
                            text.replace("Oracle:", r"Oracle:Draw a card.\n")):
                self.assertIsNone(transition_paths.propose(changed))
            case = [hashlib.sha256(text.encode()).hexdigest(), ["storm:h:damage"]]
            with patch.dict(scenarios171.CASES, {"Test": case}), self.assertRaisesRegex(ValueError, "Incomplete storm"):
                scenarios171.profile(text)

    def test_active_probes_require_both_seats_and_one_printing(self):
        game = dict(position=0, printing="TST/2", seed=921,
                    counts={"stack_ability": 1}, trace="01" * 32)
        first = json.dumps(game)
        second = json.dumps(dict(game, position=1))
        raw = first + "\n" + second
        self.assertEqual(review_interactions.check_result(raw, "TST/2", 921)["stack_ability"], 2)
        for wrong in (first, first + "\n" + first, raw.replace("921", "819", 1),
                      raw.replace("TST/2", "TST/3", 1), raw.replace("01", "", 1)):
            with self.assertRaises(ValueError):
                review_interactions.check_result(wrong, "TST/2", 921)

    def test_ordinary_creature_is_not_a_bounce_land(self):
        text = ("Name:Test\nManaCost:3 U\nTypes:Creature Bird\nPT:2/2\n"
                "SVar:TrigBounce:DB$ ChangeZone | Origin$ Battlefield | Destination$ Hand | ChangeType$ Land.YouCtrl")
        tags = migration.features(text)
        self.assertIn("effect:ReturnControlledLand", tags)
        self.assertNotIn("effect:ReturnLand", tags)
        row = dict(name="Test", status="active", features=tags, cases=[migration.BOUNCE_CASE])
        self.assertIn(migration.TARGET_ACTIVATION, [r["case"] for r in migration.missing_mechanic_cases([row])])

    def test_token_key_and_count_must_match(self):
        text = instant("Storm", "Token | TokenAmount$ 2 | TokenScript$ r_1_1_goblin | TokenOwner$ You",
                       "Create two 1/1 red Goblin creature tokens.")
        self.assertEqual(transition_paths.propose(text), ["storm:s:tk2.r_1_1_goblin"])
        self.assertIsNone(transition_paths.propose(text.replace("r_1_1_goblin", "g_1_1_squirrel")))
        self.assertIsNone(transition_paths.propose(text.replace("TokenAmount$ 2", "TokenAmount$ 3")))
