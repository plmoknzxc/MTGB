"""Admission boundaries for keyword + effect combinations."""
import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import modular
import pairs167


class KeywordPairs(unittest.TestCase):
    def test_same_name_is_not_enough(self):
        self.assertIsNone(pairs167.profile("Name:New card\nK:Echo:2 R"))
        for name in pairs167.CASES:
            with self.subTest(name=name), self.assertRaises(ValueError):
                pairs167.profile(f"Name:{name}\nK:Echo:2 R")

    def test_same_keywords_do_not_override_target_limits(self):
        script = "Name:Test spell\nManaCost:1 U\nTypes:Sorcery\nK:Cycling:2\nA:SP$ ChangeZone | TargetMin$ 2 | TargetMax$ 2"
        row = [hashlib.sha256(script.encode()).hexdigest(), "spell", "bounce", 2, 0, ""]
        with patch.dict(pairs167.CASES, {"Test spell": row}), patch.object(
            modular, "localized", return_value={"Test spell": "将两个目标生物移回手上。\n循环{2}"}
        ):
            spec = pairs167.profile(script)
            self.assertEqual(spec["requires"], [pairs167.SUITES["Cycling"]])
            self.assertEqual(spec["trigger"], "将两个目标生物移回手上。")
            with self.assertRaises(ValueError):
                pairs167.profile(script.replace("TargetMin$ 2", "TargetMin$ 0"))

    def test_activation_keeps_printed_cost_and_keyword_prompt_separate(self):
        script = "Name:Test creature\nManaCost:1 R\nTypes:Creature\nPT:1/1\nK:Echo:2 R\nA:AB$ Pump | Cost$ R | NumAtt$ +1"
        row = [hashlib.sha256(script.encode()).hexdigest(), "activate", "power", 1, 0, ""]
        with patch.dict(pairs167.CASES, {"Test creature": row}), patch.object(
            modular, "localized", return_value={"Test creature": "返响{2}{R}\n{R}：此生物得+1/+0。"}
        ):
            spec = pairs167.profile(script)
            self.assertEqual(spec["triggerTexts"]["ECHO"], "返响{2}{R}")
            self.assertEqual(spec["trigger"], "{R}：此生物得+1/+0。")
            self.assertEqual(spec["cost"], "R")
