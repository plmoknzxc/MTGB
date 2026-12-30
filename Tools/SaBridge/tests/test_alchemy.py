"""Admission for catalog-only rebalances never aliases the unmodified card."""
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from card_data import printing_catalog
import alchemy_profiles as profile


class AlchemyCoverage(unittest.TestCase):
    def test_cohort_identity(self):
        rows = profile.cases()
        self.assertEqual(len(rows), 228)
        self.assertEqual(len({k for r in rows.values() for k in r["printings"]}), 233)
        self.assertEqual(sum("local" in r for r in rows.values()), 14)
        for name, r in rows.items():
            self.assertEqual(set(r["identity"]), set(r["printings"]))
            original = dict(name=name, zh=r["zh"], prints=dict.fromkeys(r["printings"], "outside_search"),
                            probe="unmatched" if "local" in r else "loaded",
                            script_sha256=None if "local" in r else r["script_sha256"])
            self.assertTrue(profile.reviewed(original), name)
            for bad in (dict(name=name[2:]), dict(zh=""), dict(prints={}), dict(script_sha256="0"*64)):
                self.assertFalse(profile.reviewed(dict(original, **bad)), name)
            if "local" in r:
                profile.runtime(name, r["local"])
                with self.assertRaises(ValueError):
                    profile.runtime(name, r["local"].replace("A-", "", 1))

    def test_no_base_printing_or_unreviewed_face(self):
        row = profile.cases()["A-Blessed Hippogriff"]
        path = self.enterContext(printing_catalog())
        with path.open(encoding="utf-8-sig") as h:
            record = next(x for line in h if (x := json.loads(line))["key"] == row["key"])
        profile.verify_printing(row["name"], record)
        for key, value in (("key", "CLB/12"), ("name", "Blessed Hippogriff"),
                           ("ambiguous", True), ("splitType", "None")):
            with self.assertRaises(ValueError):
                profile.verify_printing(row["name"], dict(record, **{key: value}))
        wrong = copy.deepcopy(record)
        wrong["faces"][1]["manaCost"] = "{0}"
        with self.assertRaises(ValueError):
            profile.verify_printing(row["name"], wrong)

    def test_face_choices(self):
        for r in profile.cases().values():
            _, labels = profile.rules(r, dict.fromkeys(r["faces"], "中文"))
            self.assertEqual("ReverseName" in labels, r["group"] in ("Transform", "Modal"))
            self.assertEqual("SideSpell" in labels, r["group"] in ("Adventure", "Modal"))
