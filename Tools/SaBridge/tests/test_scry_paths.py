import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import review_groups
import scenarios171
from scry_paths import spell_path


class ScryPaths(unittest.TestCase):
    sample = ("Name:Test Jet\nManaCost:1 R\nTypes:Instant\n"
              "A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 2 | SubAbility$ DBScry\n"
              "SVar:DBScry:DB$ Scry | ScryNum$ 2\n"
              "Oracle:Test Jet deals 2 damage to any target. Scry 2.")

    def test_same_shape_different_amount_or_target(self):
        self.assertEqual(spell_path(self.sample), "sp:b:loseB2,scry2")
        self.assertEqual(spell_path(self.sample.replace("NumDmg$ 2", "NumDmg$ 3")
                                   .replace("2 damage", "3 damage")), "sp:b:loseB3,scry2")
        self.assertEqual(spell_path(self.sample.replace("any target", "target creature")
                                   .replace("ValidTgts$ Any", "ValidTgts$ Creature")), "sp:x:dmg2,scry2")
        # Expected damage must remain independent of the implementation.
        self.assertEqual(spell_path(self.sample.replace("NumDmg$ 2", "NumDmg$ 9")), "sp:b:loseB2,scry2")

    def test_changed_link_order_or_extra_step_needs_review(self):
        for src, dst in [("DBScry\n", "DBScryExtra\n"), ("ScryNum$ 2", "ScryNum$ 1"),
                         ("ScryNum$ 2", "ScryNum$ 2 | SubAbility$ DBDraw"),
                         ("Oracle:", "K:Rebound\nOracle:"), ("Scry 2.", "Scry 2. Draw a card."),
                         ("Test Jet deals 2 damage to any target. Scry 2.",
                          "Scry 2. Test Jet deals 2 damage to any target.")]:
            self.assertIsNone(spell_path(self.sample.replace(src, dst)), src)

    def test_proposal_cannot_approve_or_replace_expectations(self):
        self.assertIsNone(scenarios171.profile(self.sample))
        sha = hashlib.sha256(self.sample.encode()).hexdigest()
        with patch.dict(scenarios171.CASES, {"Test Jet": [sha, ["sp:b:loseB1,scry2"]]}), \
                patch.object(scenarios171, "SCRY_CASES", {"Test Jet"}):
            with self.assertRaisesRegex(ValueError, "Changed scry path"):
                scenarios171.profile(self.sample)
            with self.assertRaisesRegex(ValueError, "Stale action paths"):
                scenarios171.profile(self.sample + "\n")

    def test_prior_queue_and_draft_are_excluded_before_grouping(self):
        rows = [dict(name=n, status="missing_parts", missing=[["link", "SubAbility", "DBScry"]])
                for n in ("A", "B", "C")]
        rows.append(dict(name="Draft", status="known_parts", missing=[]))
        scripts = {"Draft": ["Oracle:Draft this face up. Scry 1."]}
        self.assertEqual(list(review_groups.select(rows, scripts, {"A"}, 3)), [])
        self.assertEqual([r[0] for r in review_groups.select(rows, scripts, {"A"}, 2)], ["B", "C"])

    def test_distinct_draw_order_and_death_events(self):
        body = ("Name:Probe\nManaCost:U\nTypes:Creature Wizard\nPT:1/1\n"
                "T:Mode$ ChangesZone\nOracle:")
        paths = review_groups.suggest_paths
        self.assertEqual(paths(body+"When this creature enters, draw a card, then scry 2."),
                         ["e:s:draw1,scry2"])
        self.assertIsNone(paths(body+"When this creature enters, scry 2, then draw a card."))
        self.assertEqual(paths(body+"Whenever a creature you control dies, scry 1."),
                         ["dead:s:scry1", "d:s:scry1"])
        self.assertIsNone(paths(body+"Whenever another creature you control dies, scry 1."))
        self.assertIsNone(paths(body.replace("PT:", "K:Double team\nPT:") +
                                "Whenever this creature attacks, scry 1."))

    def test_mana_filter_cannot_use_independent_tap_fixture(self):
        land = ("Name:Probe\nManaCost:no cost\nTypes:Land\nT:Mode$ ChangesZone\n"
                "A:AB$ Mana | Cost$ T | Produced$ C\n"
                r"Oracle:When this land enters, scry 1.\n{T}: Add {C}.")
        self.assertEqual(review_groups.suggest_paths(land), ["land:s:scry1", "mana:s:C"])
        self.assertIsNone(review_groups.suggest_paths(land.replace("Cost$ T", "Cost$ 1 T")))
        self.assertIsNone(review_groups.suggest_paths(land + r"\n{1}, {T}: Add one mana of any color."))
