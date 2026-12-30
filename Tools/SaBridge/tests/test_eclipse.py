"""Both faces, their exact print variants and their separate proof obligations."""
from collections import Counter
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import eclipse_profiles as profile
from audit_printings import expected_layout


class EclipseCoverage(unittest.TestCase):
    def test_exact_face_pairs_and_prints(self):
        rows = profile.cases()
        self.assertEqual(Counter(r["group"] for r in rows.values()),
                         {"modal_dfc": 39, "transform": 387})
        self.assertEqual(Counter(r["family"] for r in rows.values()),
                         {"moon": 162, "dawn": 108, "dusk": 156})
        for name, row in rows.items():
            card = dict(name=name, script_sha256=row["script_sha256"], zh=row["zh"],
                        probe="loaded", prints=dict.fromkeys(row["printings"], "other_layout"))
            self.assertTrue(profile.reviewed(card), name)
            for change in (dict(prints={}), dict(zh="错误"), dict(probe="error"),
                           dict(script_sha256="wrong")):
                self.assertFalse(profile.reviewed(dict(card, **change)), name)
            with self.assertRaises(ValueError):
                profile.runtime(name, "Name:" + name)
            with self.assertRaises(ValueError):
                expected_layout(name, row["key"] + "?", {})
            for key in row["printings"]:
                self.assertEqual(expected_layout(name, key, {}), row["group"])
                faces = [dict(name=f) for f in row["faces"]]
                record = dict(name=name, key=key, ambiguous=False,
                              splitType=profile.LAYOUT[row["group"]], faces=faces)
                profile.verify_printing(name, record)
                for change in (dict(ambiguous=True), dict(splitType="Split"), dict(faces=faces[:1]),
                               dict(name=name+"?"), dict(faces=faces[::-1])):
                    with self.assertRaises(ValueError):
                        profile.verify_printing(name, dict(record, **change))

    def test_modal_choices_are_not_transformations(self):
        import eclipse_protocol
        from types import SimpleNamespace
        for name, row in profile.cases().items():
            spec = dict(fixture=row["seq"], lane=row["lane"])
            with patch.dict(sys.modules, {"land_smoke": SimpleNamespace(KEYS={name:row["key"]})}), \
                    patch.dict(sys.modules, {"eclipse_modal_protocol": SimpleNamespace(check=lambda *_: "modal_dfc"),
                                             "eclipse_transform_protocol": SimpleNamespace(check=lambda *_: "transform")}):
                self.assertEqual(eclipse_protocol.check(name, row, spec), row["group"])
                for change in (dict(fixture=spec["fixture"]+1), dict(lane="spell")):
                    with self.assertRaises(ValueError):
                        eclipse_protocol.check(name, row, dict(spec, **change))
            front, back = row["faces"]
            text, fields = profile.rules(row, {front:"正面", back:"背面"})
            self.assertEqual((text, fields["ReverseName"], fields["ReverseRules"]),
                             ("正面",row["names"][1],"背面"))
            self.assertEqual("SideSpell" in fields, row["group"] == "modal_dfc")
            for face in set(row["faces"]) - profile.VANILLA:
                with self.assertRaises(ValueError):
                    profile.rules(row, {front:"正面", back:"背面", face:"English only"})

    def test_no_credit_for_missing_or_unrelated_evidence(self):
        import migration
        name = "Gwen Stacy"
        row = profile.cases()[name]
        case = dict(name=name, status="active", script_sha256=row["script_sha256"],
                    cases=[profile.CASE], features=["A:AB:SetState", "A:AB:Dig"])
        def missing(**changes):
            return list(migration.missing_mechanic_cases([dict(case, **changes)]))
        self.assertFalse(missing())
        self.assertTrue(missing(cases=[]))
        self.assertTrue(missing(features=["type:Creature"]))
        self.assertTrue(missing(script_sha256="wrong"))


if __name__ == "__main__":
    unittest.main()
