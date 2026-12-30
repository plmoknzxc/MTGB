import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import single166


class SingleActionWitnesses(unittest.TestCase):
    def test_no_match_by_operation_or_name_alone(self):
        self.assertIsNone(single166.profile("Name:Unknown\nA:AB$ Tap | Cost$ T"))
        for name in single166.CASES:
            with self.subTest(name=name), self.assertRaises(ValueError):
                single166.profile("Name:" + name + "\nA:AB$ Tap | Cost$ T")

    def test_optional_prompts_need_chinese_choice_text(self):
        script = "Name:Optional sample\nManaCost:W\nTypes:Creature\nPT:1/1\nT:Mode$ ChangesZone | OptionalDecider$ You"
        record = [hashlib.sha256(script.encode()).hexdigest(), "entry", "mill", 2, 0, ""]
        with patch.dict(single166.CASES, {"Optional sample": record}):
            for text in ("When this creature enters", "当此生物进场时，磨两张牌。"):
                with patch("modular.localized", return_value={"Optional sample": text}), self.assertRaises(ValueError):
                    single166.profile(script)
            text = "当此生物进场时，你可以磨两张牌。"
            with patch("modular.localized", return_value={"Optional sample": text}):
                self.assertEqual(single166.profile(script)["trigger"], text)
