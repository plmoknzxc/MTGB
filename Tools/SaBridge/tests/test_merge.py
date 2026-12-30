"""Regression contracts for alternate layouts and physical front printings."""
from collections import Counter
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from card_data import printing_catalog
import merge_profiles as profile


class MergeCoverage(unittest.TestCase):
    def test_physical_identity(self):
        rows = profile.cases()
        self.assertEqual(Counter(r["family"] for r in rows.values()), dict(meld=14, mutate=34, flip=20))
        self.assertEqual(len({k for r in rows.values() for k in r["printings"]}), 196)
        for name, r in rows.items():
            self.assertEqual(set(r["identity"]), set(r["printings"]))
            source = dict(name=name, zh=r["zh"], prints=dict.fromkeys(r["printings"], "other_layout"),
                          probe="loaded", script_sha256=r["script_sha256"])
            self.assertTrue(profile.reviewed(source), name)
            for bad in (dict(zh=""), dict(prints={}), dict(probe="unmatched"), dict(script_sha256="0"*64)):
                self.assertFalse(profile.reviewed(dict(source, **bad)), name)
            with self.assertRaises(ValueError):
                profile.runtime(name, "Name:" + name)

    def test_physical_prints_and_face_identity(self):
        rows = profile.cases()
        path = self.enterContext(printing_catalog())
        remaining = {key for r in rows.values() for key in r["printings"]}
        with path.open(encoding="utf-8-sig") as h:
            for line in h:
                record = json.loads(line)
                if record["key"] not in remaining:
                    continue
                remaining.remove(record["key"])
                name = record["name"]
                profile.verify_printing(name, record)
                for key, value in (("key", "XX/1"), ("ambiguous", True), ("splitType", "Unknown")):
                    with self.assertRaises(ValueError):
                        profile.verify_printing(name, dict(record, **{key: value}))
                wrong = copy.deepcopy(record)
                wrong["faces"][-1]["name"] += " modified"
                with self.assertRaises(ValueError):
                    profile.verify_printing(name, wrong)
        self.assertFalse(remaining)

    def test_face_labels(self):
        for r in profile.cases().values():
            _, labels = profile.rules(r, dict.fromkeys(r["faces"], "中文"))
            self.assertEqual("ReverseName" in labels, len(r["faces"]) == 2)
            if len(r["faces"]) == 2:
                self.assertEqual(labels["ReverseName"], r["names"][1])
                with self.assertRaises(ValueError):
                    profile.rules(r, {r["faces"][0]: "中文", r["faces"][1]: "English only"})
