import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import review165


class SupplementalCards(unittest.TestCase):
    def test_exact_names_and_chinese(self):
        localized = review165.translations()
        self.assertEqual(len(localized), 26)
        self.assertEqual(localized.keys(), review165.REVIEW.keys())
        for label, rules in localized.values():
            self.assertRegex(label, "[一-鿿]")
            self.assertRegex(rules, "[一-鿿]")

    def test_no_broad_approval(self):
        for name, (key, digest, _) in review165.REVIEW.items():
            good = dict(name=name, prints={key:"outside_batch"}, script_sha256=digest,
                        status="load_error" if name=="Salvaged Imitations" else "translation_review")
            self.assertTrue(review165.reviewed(good))
            for bad in (dict(status="mapping_review"), dict(script_sha256="edited"),
                        dict(prints={key:"active"}), dict(prints={key:"outside_batch","X/1":"outside_batch"})):
                self.assertFalse(review165.reviewed({**good, **bad}))

    def test_changed_source_is_not_patched(self):
        for name in review165.REVIEW:
            script = "Name:" + name + "\nManaCost:U\nTypes:Instant"
            self.assertIsNone(review165.profile(script))
            with self.assertRaises(ValueError):
                review165.runtime(name, script)
        other = "Name:Another card\nCost$ XMin1 X G U |"
        self.assertEqual(review165.runtime("Another card", other), other)
