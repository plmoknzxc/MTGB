"""Reject mixed face, reordered variant, and stale source evidence."""
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import mosaic_profiles as mosaic
from audit_printings import expected_layout


class MosaicCoverage(unittest.TestCase):
    def test_level_scenarios_are_not_generic_combat_receipts(self):
        import migration
        name = "Hada Spy Patrol"
        row = mosaic.cases()[name]
        case = dict(name=name, status="active", script_sha256=row["script_sha256"],
                    cases=[mosaic.CASE], features=["effect:ConditionalSelf", "S:Mode:CantBlockBy"])
        missing = lambda **updates: list(migration.missing_mechanic_cases([dict(case, **updates)]))
        self.assertFalse(missing())
        self.assertTrue(missing(features=["type:Creature"]))
        self.assertTrue(missing(cases=[]))
        self.assertTrue(missing(script_sha256="wrong"))


    def test_checks_are_per_printing_and_per_face(self):
        rows = mosaic.cases()
        self.assertEqual(Counter(r["group"] for r in rows.values()), {
            "class": 35, "leveler": 25, "prototype": 17,
            "case": 15, "prepare": 71, "split": 128,
        })
        self.assertEqual(sum(len(r["printings"]) for r in rows.values()), 541)
        for name, row in rows.items():
            card = dict(name=name, script_sha256=row["script_sha256"], zh=row["zh"],
                        probe="loaded", prints=dict.fromkeys(row["printings"], "other_layout"))
            self.assertTrue(mosaic.reviewed(card), name)
            for change in [dict(prints={}), dict(zh="错误"), dict(probe="error"),
                           dict(script_sha256="wrong")]:
                self.assertFalse(mosaic.reviewed(dict(card, **change)), name)
            absent = dict(card, script_sha256=None, probe="unmatched")
            self.assertEqual(mosaic.reviewed(absent), row["group"] == "split")
            with self.assertRaises(ValueError):
                mosaic.runtime(name, "Name:" + name)
            with self.assertRaises(ValueError):
                expected_layout(name, row["key"] + "?", {})
            kind = {"split": "Split", "prepare": "Prepare"}.get(row["group"], "None")
            for key in row["printings"]:
                self.assertEqual(expected_layout(name, key, {}), row["group"])
                actual = dict(name=name, key=key, ambiguous=False, splitType=kind,
                              faces=[dict(name=f) for f in row["faces"]])
                mosaic.verify_printing(name, actual)
                for change in [dict(ambiguous=True), dict(splitType="Modal"), dict(faces=[]),
                               dict(name=name + "?")]:
                    with self.assertRaises(ValueError):
                        mosaic.verify_printing(name, dict(actual, **change))
                if len(actual["faces"]) > 1:
                    with self.assertRaises(ValueError):
                        mosaic.verify_printing(name, dict(actual, faces=actual["faces"][::-1]))

    def test_split_lookup_keeps_both_halves_and_distinguishes_cards(self):
        script = "Name:Fire\nAlternateMode:Split\nALTERNATE\nName:Ice\n"
        self.assertEqual(mosaic.identity(script), "Fire // Ice")
        self.assertNotEqual(mosaic.identity(script.replace("Name:Ice", "Name:Water")), "Fire // Ice")
        self.assertEqual(mosaic.identity(script.replace(":Split", ":Prepare")), "Fire")
        for name, row in mosaic.cases().items():
            if "local" in row:
                self.assertEqual(mosaic.identity(row["local"]), name)
            if "replacement" in row:
                self.assertEqual(mosaic.identity(row["replacement"]), name)

    def test_every_profile_reaches_the_dedicated_runner(self):
        from unittest.mock import patch
        import pipeline_smoke
        with patch("mosaic_protocol.check") as run:
            for name, row in mosaic.cases().items():
                spec = dict(kind="Entry", event="play_entry", target="trigger202",
                            lane=row["lane"], fixture=row["seq"])
                pipeline_smoke.check(name, spec)
                run.assert_called_once_with(name, row, spec)
                run.reset_mock()

    def test_both_rules_faces_need_localization(self):
        for name, row in mosaic.cases().items():
            text = {face: "牌面" + str(i) for i, face in enumerate(row["faces"])}
            text[name] = "中文规则"
            main, labels = mosaic.rules(row, text)
            self.assertEqual(main, "中文规则")
            if row["group"] == "split":
                self.assertEqual(labels, dict(SplitLeft="牌面0", SplitRight="牌面1"))
            if row["group"] == "prepare":
                self.assertEqual(labels, dict(PrepareName=row["names"][1], PrepareRules="牌面1"))
            for face in row["faces"]:
                with self.assertRaises(ValueError):
                    mosaic.rules(row, {**text, face: "English only"})


if __name__ == "__main__":
    unittest.main()
