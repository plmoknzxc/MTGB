"""Do not let an unrelated ability with the same SA operation bypass its tests."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from migration import TARGET_ACTIVATION, missing_mechanic_cases


class PickTwoCoverageTests(unittest.TestCase):
    def missing(self, name, features, cases):
        card = dict(status="active", name=name, features=features, cases=cases)
        return list(missing_mechanic_cases([card]))

    def test_distinguish_public_reveal_and_evasion_from_private_peek_and_loyalty(self):
        for tag, generic, names in [
            ("A:AB:PeekAndReveal", "catalog_peek::only_controller_sees_target_library_after_resolution",
             ["Druidic Satchel"]),
            ("A:AB:Effect", "catalog_walkers::bounce_or_draw",
             ["Goblin Tunneler", "Crafty Pathmage", "Dwarven Nomad", "Dwarven Warriors",
              "Pathmaker Initiate", "Sneaking Guide"]),
        ]:
            for name in names:
                with self.subTest(name=name):
                    self.assertTrue(self.missing(name, [tag], [generic]))
                    self.assertFalse(self.missing(name, [tag], [TARGET_ACTIVATION]))
            self.assertTrue(self.missing("Other", [tag], [TARGET_ACTIVATION]))
            self.assertFalse(self.missing("Other", [tag], [generic]))

    def test_token_sources_still_require_token_evidence(self):
        for name in ("Druidic Satchel", "Timely Reinforcements"):
            features = ["effect:CreatureToken"]
            self.assertTrue(self.missing(name, features, [TARGET_ACTIVATION]))
            self.assertFalse(self.missing(name, features, [TARGET_ACTIVATION, "catalog_tokens::every_token_source"]))
