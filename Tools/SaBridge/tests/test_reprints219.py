import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import replay_printings
import reprints
from reprints219 import BATCH
from reviewed_reprints import ReviewedReprints


class Reprints219(unittest.TestCase):
    def test_scope_is_disjoint_and_legacy_entries_are_reviewed(self):
        self.assertIs(reprints.BATCHES[219], BATCH)
        self.assertEqual((len(BATCH.review), len(BATCH.extra), len(BATCH.reversible)), (126, 212, 60))
        self.assertEqual(len(BATCH.legacy_scripts), 21)
        for digest in BATCH.legacy_scripts.values():
            self.assertRegex(digest, r"^[0-9a-f]{64}$")
        for number, batch in reprints.BATCHES.items():
            if number < 219:
                self.assertTrue(BATCH.extra.keys().isdisjoint(batch.extra))
        with self.assertRaises(ValueError):
            ReviewedReprints({"A": ("A/1", "B/1")}, legacy_scripts={"B": "digest"})

    def test_legacy_aliases_round_trip_without_claiming_per_print_effects(self):
        legacy = {k: n for k, n in BATCH.extra.items() if n in BATCH.legacy_scripts}
        self.assertEqual(len(legacy), 37)
        with tempfile.TemporaryDirectory() as folder:
            worker = Path(folder) / "stub"
            worker.write_bytes(b"worker")
            worker.with_name("printings.tsv").write_text(
                "header\n" + "".join(f"{k}\t{n}\n" for k, n in legacy.items()), encoding="utf8")
            seen = []
            trial = dict(cards={}, checks={})
            with patch.object(replay_printings, "verify_faces", lambda _, pair: seen.extend(pair)):
                proof, scope = replay_printings.grouped(legacy, trial, worker, {}, self.fail, jobs=2)
            self.assertCountEqual(seen, legacy.items())
            self.assertEqual(proof["passed"], legacy)
            self.assertEqual(scope["identities"], legacy)
            self.assertEqual(scope["legacy_scripts"], BATCH.legacy_scripts)
            self.assertEqual(scope["effects"], {})
            for delta in ({"REX/25": "Plains"}, {"FAKE/1": "Forest"}, {"PRES/1": "Angel of Glory's Rise"}):
                with self.subTest(delta=delta), self.assertRaisesRegex(ValueError, "Missing script hash"):
                    replay_printings.grouped(delta, trial, worker, {}, self.fail)

    def test_retained_case_and_pinned_digest_required_for_legacy_alias(self):
        from pipeline import verify_delta
        name = "Forest"
        batch = ReviewedReprints({name: BATCH.review[name]},
                                 legacy_scripts={name: BATCH.legacy_scripts[name]})
        trial = {"cards": {}}
        base, front, back = batch.review[name]
        before = dict(name=name, script_sha256=batch.legacy_scripts[name], status="active",
                      cases=["catalog_lands"], prints={base: "active", front: "other_layout",
                                                      back: "outside_search"})
        after = dict(before, prints=dict.fromkeys(before["prints"], "active"))
        self.assertEqual(verify_delta([before], [after], trial, reprint_batch=batch), batch.extra)
        for change in ({"script_sha256": "changed"}, {"cases": []}):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "Unexpected reprint"):
                verify_delta([before | change], [after | change], trial, reprint_batch=batch)
