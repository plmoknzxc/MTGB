"""Batch 226 printing and layout approval is independent of castability."""
from collections import Counter
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from card_data import printing_catalog
import aligned_profiles as profile


class AlignedCoverage(unittest.TestCase):
    def test_legacy_identity(self):
        rows = profile.cases()
        self.assertEqual(Counter(r["alias"] for r in rows.values()), dict(same=30, flavor=29, punctuation=2))
        prints = Counter(k for r in rows.values() for k in r["prior"].values())
        self.assertEqual(prints, dict(outside_search=91, other_layout=13, multiple_scripts=1))
        for n, r in rows.items():
            missing = "local" in r or n == "Bind"
            old = dict(name=n, prints=r["prior"], zh=r["prior_zh"],
                       probe="unmatched" if missing else "loaded",
                       script_sha256=None if missing else r["script_sha256"])
            self.assertTrue(profile.reviewed(old), n)
            for bad in (dict(zh="changed"), dict(prints={}), dict(probe="error"), dict(script_sha256="0"*64)):
                self.assertFalse(profile.reviewed(dict(old, **bad)), n)
            with self.assertRaises(ValueError):
                profile.runtime(n, "Name:" + n)

    def test_layout_and_labels(self):
        rows = profile.cases()
        self.assertEqual(Counter(r["group"] for r in rows.values()),
                         {"None": 56, "Adventure": 1, "Transform": 3, "Vengeance": 1})
        for n, r in rows.items():
            _, labels = profile.rules(r, dict.fromkeys(r["faces"], "中文"))
            self.assertEqual("ReverseName" in labels, r["group"] == "Transform")
            self.assertEqual(labels.get("AlignedRules"), None if r["group"] == "Transform" else "中文")
            self.assertEqual("SideSpell" in labels, r["group"] in ("Adventure", "Vengeance"))
            with self.assertRaises(ValueError):
                profile.rules(r, dict.fromkeys(r["faces"], "English only"))
        hela = rows["Hela, Mistress of Darkness"]
        self.assertIn("AlternateMode:Vengeance", hela["replacement"])
        self.assertNotIn("AlternateMode:Adventure", hela["replacement"])
        self.assertEqual(profile.rules(hela, {})[1]["SideRules"].count("•"), 2)
        self.assertEqual(rows["Bind"]["faces"], ["Bind"])

    def test_localized_references_and_spell_modes(self):
        rows = profile.cases()
        for n, row in rows.items():
            refs = profile.REFERENCES.get(row["aligned"])
            if not refs:
                continue
            self.assertEqual(row["alias"], "flavor")
            lines = dict.fromkeys(row["faces"], "和".join(refs))
            front, labels = profile.rules(row, lines)
            self.assertIn(row["zh"], front)
            for name in refs:
                self.assertNotIn(name, front)
            if len(row["faces"]) > 1:
                self.assertIn(row["names"][1], labels["ReverseRules"])
        title = "Stone Drake"
        text, _ = profile.rules(rows[title], {title: "飞行\n分心～横置目标地。\n迷惑～弃牌。"})
        self.assertEqual(text.count("•"), 2)

    def test_underlying_printings(self):
        rows = profile.cases()
        seen = {k for r in rows.values() for k in r["search"]}
        self.assertEqual(len(seen), 14)
        index = {k: n for n, r in rows.items() for k in r["search"]}
        path = self.enterContext(printing_catalog())
        profile.admit(path, rows, index, seen)
        self.assertEqual(len(index), 105)
        with path.open(encoding="utf-8-sig") as h:
            for line in h:
                rec = json.loads(line)
                if rec["key"] not in index:
                    continue
                name = index.pop(rec["key"])
                profile.verify_printing(name, rec)
                for key, value in (("key", "XX/1"), ("ambiguous", True), ("splitType", "Unknown")):
                    with self.assertRaises(ValueError):
                        profile.verify_printing(name, dict(rec, **{key: value}))
                wrong = copy.deepcopy(rec)
                wrong["faces"][-1]["name"] += " changed"
                with self.assertRaises(ValueError):
                    profile.verify_printing(name, wrong)
        self.assertFalse(index)
