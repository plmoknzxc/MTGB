"""Keep each Terra effect pinned to its real printings and setup."""
from collections import Counter
import json
import tempfile
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import terra_profiles as terra
import atlas_profiles as atlas


class TerraCoverage(unittest.TestCase):
    def test_every_printing_has_the_expected_source(self):
        rows = terra.cases()
        self.assertEqual(Counter(r["category"] for r in rows.values()),
                         {"perm": 143, "walker": 43, "spell": 115})
        self.assertEqual(sum(len(r["printings"]) for r in rows.values()), 785)
        for name, row in rows.items():
            card = dict(name=name, probe="loaded", zh=row["zh"],
                        script_sha256=row["script_sha256"],
                        prints={k: terra.prior_status(k) for k in row["printings"]})
            self.assertTrue(terra.reviewed(card), name)
            for change in [dict(probe="error"), dict(zh=""), dict(script_sha256=""),
                           dict(prints=dict(card["prints"], unexpected="outside_batch"))]:
                self.assertFalse(terra.reviewed(dict(card, **change)), name)
            with self.assertRaises(ValueError):
                terra.runtime(name, "Name:" + name + "\nChanged")
        self.assertEqual(terra.runtime("other", "unchanged"), "unchanged")

    def test_variants_are_not_guessed_from_a_card_name(self):
        self.assertEqual(len(terra.VARIANTS.extra), 8)
        self.assertEqual(terra.VARIANTS.reversible, {"SLD/1327", "SLD/1510", "SLD/1556"})
        for name, (base, *extra) in terra.VARIANTS.review.items():
            row = terra.cases()[name]
            self.assertTrue(set([base, *extra]).issubset(row["printings"]))
            self.assertEqual(terra.prior_status(base), "outside_batch")
            for key in extra:
                self.assertEqual(terra.prior_status(key),
                                 "other_layout" if key in terra.VARIANTS.reversible else "outside_search")

    def test_reviewed_art_in_runtime_audit(self):
        from audit_printings import expected_layout
        for key in terra.VARIANTS.reversible:
            name = terra.VARIANTS.extra[key]
            self.assertEqual(expected_layout(name, key, {}), "reversible_card")
            with self.assertRaises(ValueError):
                expected_layout(name + "?", key, {})
        for key, name in atlas.OMEN_REVERSES.items():
            with self.assertRaises(ValueError):
                atlas.verify_omen_pair(key, name, {}, None, None)

    def test_omen_back_art_keeps_both_faces_and_cannot_rebind(self):
        fronts = {key[:-1]: n for key, n in atlas.OMEN_REVERSES.items()}
        records = [dict(key=k, name=n, ambiguous=False, splitType="Omen", deckLimit=4,
                        faces=[dict(name=f) for f in atlas.cases()[n]["faces"]])
                   for k, n in (fronts | atlas.OMEN_REVERSES).items()]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "catalog.jsonl"

            def apply(rows, search):
                path.write_text("\n".join(map(json.dumps, rows)), encoding="utf8")
                index = fronts.copy()
                atlas.admit_omen_reverses(path, index, search)
                return index

            self.assertEqual(apply(records, set(fronts)), fronts | atlas.OMEN_REVERSES)
            with self.assertRaises(ValueError):
                apply(records, set(fronts) | set(atlas.OMEN_REVERSES))
            for change in [dict(ambiguous=True), dict(faces=records[-1]["faces"][::-1]),
                           dict(deckLimit=1), dict(splitType="Adventure")]:
                with self.assertRaises(ValueError):
                    apply(records[:-1] + [dict(records[-1], **change)], set(fronts))
            for changed in [records[:-1], records + [records[-1]]]:
                with self.assertRaises(ValueError):
                    apply(changed, set(fronts))

    def test_effect_witness_requires_matching_receipt_and_script(self):
        import migration
        name = "Caribou Range"
        row = terra.cases()[name]
        case = dict(name=name, status="active", script_sha256=row["script_sha256"],
                    cases=[terra.CASE], features=["K:Enchant", "A:AB:GainLife"])
        missing = lambda **updates: list(migration.missing_mechanic_cases([dict(case, **updates)]))
        self.assertFalse(missing())
        self.assertTrue(missing(cases=[]))
        self.assertTrue(missing(script_sha256="wrong"))
        self.assertTrue(missing(features=["A:AB:Mill"]))
        self.assertTrue(missing(features=["type:Creature"]))

    def test_draft_support_has_separate_coverage(self):
        names = {n for n, r in terra.cases().items() if r.get("draft_scope") == "combat-only"}
        self.assertEqual(names, {"Agent of Acquisitions", "Cogwork Librarian",
                                 "Leovold's Operative", "Lore Seeker", "Whispergear Sneak"})
        self.assertFalse(any(k.startswith("SUNF/") for row in terra.cases().values()
                             for k in row["printings"]))


if __name__ == "__main__":
    unittest.main()
