"""Keep profile admission independent from the two in-game cast paths."""
import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from flashback_spells import CASES, profile


class FlashbackAdmission(unittest.TestCase):
    script = "Name:Probe\nManaCost:3 U\nTypes:Sorcery\nA:SP$ Draw\nK:Flashback:1 U PayLife<3>"
    text = r"目标牌手抓两张牌。\n返照～{1}{U}，支付3点生命。"

    def setUp(self):
        entry = dict(case="target_draw", x="2", y="0", sha256=hashlib.sha256(self.script.encode()).hexdigest())
        change = patch.dict(CASES, {"Probe": entry})
        change.start()
        self.addCleanup(change.stop)

    def test_both_costs(self):
        with patch("modular.localized", return_value={"Probe": self.text}):
            spec = profile(self.script)
            self.assertEqual(spec["cost"], "1 U PayLife<3>")
            self.assertEqual(spec["lines"][0], "ManaCost:3 U")
            self.assertEqual(spec["trigger"], "目标牌手抓两张牌。")

    def test_source_drift(self):
        for s in (self.script+" ", self.script.replace("3>", "1>"), self.script.replace("Draw", "Mill")):
            self.assertIsNone(profile(s))

    def test_mismatched_text(self):
        for s in (self.text.replace("3", "2"), self.text.replace("{U}", "{W}"),
                  self.text.replace("两张牌", "two cards"), self.text.split("\\n")[0]):
            with patch("modular.localized", return_value={"Probe": s}), self.assertRaises(ValueError):
                profile(self.script)

    def test_payment_line_is_not_the_effect(self):
        entry = CASES["Probe"]
        entry["case"] = "discard_draw"
        prefix = r"弃一张牌，以作为施放此咒语的额外费用。\n"
        with patch("modular.localized", return_value={"Probe":prefix + self.text}):
            self.assertEqual(profile(self.script)["trigger"], "目标牌手抓两张牌。")
            self.assertEqual(profile(self.script)["triggerTexts"], {"AdditionalCost":"弃一张牌"})
        for wrong in ("", prefix.replace("一张", "两张")):
            with patch("modular.localized", return_value={"Probe":wrong + self.text}), self.assertRaises(ValueError):
                profile(self.script)

    def test_nonmana_price_matches_script(self):
        script = self.script.replace("1 U PayLife<3>", "Sac<3/Creature>")
        CASES["Probe"]["sha256"] = hashlib.sha256(script.encode()).hexdigest()
        text = r"抓一张牌。\n返照～牺牲三个生物。"
        with patch("modular.localized", return_value={"Probe":text}):
            self.assertEqual(profile(script)["cost"], "Sac<3/Creature>")
            self.assertEqual(profile(script)["triggerTexts"], {"FlashbackCost":"牺牲三个生物"})
        with patch("modular.localized", return_value={"Probe":text.replace("三个", "两个")}), self.assertRaises(ValueError):
            profile(script)

    def test_token_colors_are_pinned(self):
        from flashback_spells import generator
        script = "Name:Spirit Token\nManaCost:no cost\nColors:red,white\nTypes:Creature Spirit\nPT:2/2\nOracle:"
        check = dict(target="tap_spirit", trigger="派出一个衍生生物。")
        self.assertEqual(generator(check, {"rw_2_2_spirit":script})[3], 9)
        with self.assertRaises(ValueError):
            generator(check, {"rw_2_2_spirit":script.replace("red,white", "white")})
