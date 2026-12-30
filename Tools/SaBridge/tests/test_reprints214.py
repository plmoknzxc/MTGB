import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import reprints214 as review


class ReviewedReprints(unittest.TestCase):
    def setUp(self):
        self.records = {
            key: dict(name=name, key=key, deckLimit=4, faces=[dict(name=name, text="rule")],
                      ambiguous=False, splitType="None")
            for name, keys in review.REVIEW.items() for key in keys
        }
        self.base = {keys[0]: name for name, keys in review.REVIEW.items()}

    def test_identity_requires_an_exact_single_rules_face(self):
        for patch in (dict(name="Other"), dict(ambiguous=True), dict(deckLimit=1),
                      dict(splitType="Modal"), dict(faces=[]),
                      dict(faces=[dict(name="Jace Beleren", text="other")])):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                records = copy.deepcopy(self.records)
                records["SLD/746☇"].update(patch)
                review.verify_faces(records, self.base)

    def test_only_reviewed_variants_leave_deferred(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/"catalog.jsonl"
            path.write_text("".join(json.dumps(r)+"\n" for r in self.records.values()))
            other = ("other_layout", "Jace Beleren", "SLD/9999")
            deferred = [other]+[("other_layout", review.EXTRA[k], k) for k in review.REVERSIBLE]
            search = set(self.base) | review.REVERSIBLE | {other[2]}
            for bad in [search-{"SLD/746"}, search|{"PRES/17"}]:
                with self.assertRaises(ValueError):
                    review.admit(path, self.base, bad, deferred)
            index = self.base.copy()
            review.admit(path, index, search, deferred)
            self.assertEqual(index, self.base | review.EXTRA)
            self.assertEqual(len(index)-len(self.base), 12)
            self.assertEqual(deferred, [other])
