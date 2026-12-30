import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import catalog
import scenarios171
import review_queue


class TestPaths(unittest.TestCase):
    def profile(self, abilities, text, paths):
        script = "Name:Example\nManaCost:1\nTypes:Artifact\n" + abilities
        case = [hashlib.sha256(script.encode()).hexdigest(), paths]
        with patch.dict(scenarios171.CASES, {"Example": case}), patch("modular.localized", return_value={"Example": text}):
            return scenarios171.profile(script)

    def test_mixed_abilities_do_not_share_indices(self):
        rows = "A:AB$ Mana | Cost$ T | Produced$ C\nA:AB$ Draw | Cost$ 1 T | NumCards$ 1"
        text = "{T}：加{C}。\n{1}，{T}：抓一张牌。"
        with self.assertRaisesRegex(ValueError, "Missing mana"):
            self.profile(rows, text, ["a:s:draw1", "a:s:draw1"])
        check = self.profile(rows, text, ["a:s:draw1", "mana:s:C"])
        self.assertEqual(check["costs"], ["1 T"])
        self.assertEqual(check["triggerTexts"], {"0": "{1}，{T}：抓一张牌。"})
        self.assertEqual(catalog.mana_metadata(rows.splitlines()), ("None", "None"))

    def test_wrong_token_is_not_accepted(self):
        script = "A:SP$ Token | TokenScript$ c_a_food_sac"
        with self.assertRaisesRegex(ValueError, "Unverified token"):
            self.profile(script,"派出一个食品。",["sp:s:tk1.c_a_treasure_sac"])

    def test_old_identities_retained(self):
        before = {"cards":{"old":"1"}, "checks":{"old":{"event":"old"}}}
        rows = [dict(编号=str(i),英文名=n,脚本指纹="2") for i,n in enumerate(["a","b","c"],1)]
        after = {"cards":{"old":"1","b":"2"}, "checks":before["checks"]}
        self.assertEqual(review_queue.partition(rows,rows[-1:],before,after),([rows[1]],[rows[0]],[rows[2]]))
        with self.assertRaises(ValueError):
            review_queue.partition(rows+[rows[0]], [], before, after)
        with self.assertRaises(ValueError):
            review_queue.partition(rows,[dict(rows[0],编号="50")],before,after)
        for edit in ({"old":"1","b":"3"},{"b":"2"},{"old":"1","unknown":"2"}):
            with self.assertRaises(ValueError):
                review_queue.partition(rows,[],before,dict(after,cards=edit))
