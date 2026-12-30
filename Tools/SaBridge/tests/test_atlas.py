import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import atlas_profiles as atlas


class AtlasIdentity(unittest.TestCase):
    def setUp(self):
        row = dict(category="adventure", faces=["Front", "Side"],
                   printings=["ED/1"], script_sha256="pinned")
        stub = patch.object(atlas, "cases", return_value={"Front": row})
        stub.start()
        self.addCleanup(stub.stop)

    def test_never_admit_by_layout_alone(self):
        card = dict(name="Front", probe="loaded", zh="正面", script_sha256="pinned",
                    prints={"ED/1": "other_layout"})
        self.assertTrue(atlas.reviewed(card))
        for change in [dict(prints={"ED/2": "other_layout"}), dict(script_sha256="changed"),
                       dict(probe="unmatched"), dict(zh=""), dict(name="Side")]:
            self.assertFalse(atlas.reviewed(dict(card, **change)))

    def test_omen_is_distinct_even_on_reversible_art(self):
        atlas.cases()["Front"].update(omen=True, printings=["TDM/378", "TDM/51"])
        self.assertEqual(atlas.layout("Front", "TDM/378"), "reversible_card")
        self.assertEqual(atlas.layout("Front", "TDM/51"), "adventure")
        record = dict(key="TDM/378", name="Front", splitType="Omen",
                      ambiguous=False, faces=[dict(name="Front"), dict(name="Side")])
        atlas.verify_printing("Front", record)
        with self.assertRaises(ValueError):
            atlas.verify_printing("Front", dict(record, splitType="Adventure"))

    def test_face_order_and_printing_are_binding(self):
        record = dict(key="ED/1", name="Front", ambiguous=False, splitType="Adventure",
                      faces=[dict(name="Front"), dict(name="Side")])
        atlas.verify_printing("Front", record)
        for change in [dict(key="ED/2"), dict(ambiguous=True), dict(splitType="Modal"),
                       dict(faces=record["faces"][::-1]), dict(faces=record["faces"][:1])]:
            with self.assertRaises(ValueError):
                atlas.verify_printing("Front", dict(record, **change))

    def test_vanilla_front_has_no_borrowed_rules(self):
        names = dict(Front="正面", Side="副面")
        for mode, label in [("Adventure", "历险"), ("Omen", "预兆")]:
            script = f"Name:Front\nManaCost:3 G\nAlternateMode:{mode}\nALTERNATE\nName:Side\nManaCost:X U\n"
            labels = atlas.cast_labels("Front", script, names, {"Side": "抓牌。"})
            self.assertEqual(labels["FrontRules"], "")
            self.assertEqual(labels["FrontSpell"], "正面 {3}{G}")
            self.assertEqual(labels["SideSpell"], label + " · 副面 {X}{U}")
            self.assertEqual(labels["SideRules"], "抓牌。")
            with self.assertRaises(ValueError):
                atlas.cast_labels("Front", script.replace("Name:Side", "Name:Other"), names, {})
