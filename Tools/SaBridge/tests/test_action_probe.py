import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import action_probe
import scenarios171


class TestActions(unittest.TestCase):
    def setUp(self):
        self.script = ("Name:Example\nManaCost:1\nTypes:Artifact\n"
                       "A:AB$ Mana | Cost$ T\nA:AB$ Draw | Cost$ 1 T")
        self.row = {"英文名": "Example", "脚本指纹": hashlib.sha256(self.script.encode()).hexdigest()}
        self.sources = {"Example": [self.script]}

    def test_identity_and_separate_slots(self):
        items = action_probe.prepare([self.row], self.sources)
        self.assertEqual(items[0][-1], 2)
        output = "0 cast resolved\n0 1 review\n0 0 resolved"
        self.assertEqual(action_probe.parse(items, output)["Example"]["1"], "review")
        for bad in (output.splitlines()[0], output + "\n0 0 resolved",
                    output.replace("1 review", "2 resolved"), output.replace("review", "ignored")):
            with self.assertRaises(ValueError):
                action_probe.parse(items, bad)

    def test_stale_ambiguous_or_duplicate(self):
        for scripts in ([self.script + " "], [self.script] * 2):
            with self.assertRaises(ValueError):
                action_probe.prepare([self.row], {"Example": scripts})
        with self.assertRaises(ValueError):
            action_probe.prepare([self.row] * 2, self.sources)

    def test_separate_zone_paths(self):
        items = [("Example", "T:Mode$ ChangesZone\nT:Mode$ ChangesZoneAll", 0)]
        with self.assertRaises(ValueError):
            action_probe.parse(items, "0 zone0 resolved", True)
        modes = action_probe.parse(items, "0 zone0 resolved\n0 zone1 review", True)
        self.assertEqual(modes["Example"]["zone1"], "review")
        for name in ("Brilliant Halo", "Stingcaster Mage", "Undying Rage"):
            with self.assertRaisesRegex(ValueError, "updated source"):
                action_probe.corrected(name, "not a reviewed script")

    def test_smoke_cannot_authorize(self):
        self.assertIsNone(scenarios171.profile(self.script))
        incomplete = {"Example": [self.row["脚本指纹"], ["a:s:draw1"]]}
        with patch.dict(scenarios171.CASES, incomplete), patch("modular.localized", return_value={"Example": "产费：一点\n抓牌：一张"}):
            with self.assertRaisesRegex(ValueError, "Stale"):
                scenarios171.profile(self.script + " ")
            with self.assertRaisesRegex(ValueError, "Incomplete abilities"):
                scenarios171.profile(self.script)
