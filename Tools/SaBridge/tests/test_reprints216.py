import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import reprints
import replay_printings
from reviewed_reprints import ReviewedReprints


class Reprints216(unittest.TestCase):
    def test_historical_build_does_not_gain_later_aliases(self):
        older, current = reprints.BATCHES[214], reprints.BATCHES[216]
        self.assertEqual((len(current.review), len(current.extra), len(current.reversible)), (13, 28, 10))
        latest = reprints.BATCHES[218]
        self.assertEqual((len(latest.review), len(latest.extra), len(latest.reversible)), (14, 28, 10))
        self.assertFalse((older.extra.keys() | current.extra.keys()) & latest.extra.keys())
        self.assertFalse(older.extra.keys() & current.extra.keys())
        baseline = {keys[0]: n for batch in reprints.BATCHES.values() for n, keys in batch.review.items()}
        records = baseline.copy()
        for batch in reprints.BATCHES.values():
            records.update(batch.extra)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "catalog.jsonl"
            path.write_text("".join(json.dumps(dict(key=k, name=n, ambiguous=False,
                deckLimit=4, splitType="None", faces=[dict(name=n)])) + "\n" for k,n in records.items()))
            for number in range(213, max(reprints.BATCHES) + 1):
                index = baseline.copy()
                deferred = [("other_layout", records[k], k) for k in reprints.REVERSIBLE]
                reprints.admit_through(number, path, set(records.values()), index,
                                       baseline.keys() | reprints.REVERSIBLE, deferred)
                expected = baseline.copy()
                for release, batch in reprints.BATCHES.items():
                    if release <= number:
                        expected.update(batch.extra)
                self.assertEqual(index, expected)
                self.assertEqual({k for _,_,k in deferred}, reprints.REVERSIBLE - index.keys())

    def test_incomplete_or_duplicate_aliases_are_rejected(self):
        for records in [{"X": ("A", "B☇")}, {"X": ("A", "B"), "Y": ("C", "B")}]:
            with self.assertRaises(ValueError):
                ReviewedReprints(records)

    def test_both_art_ids_must_round_trip_even_with_full_effect_tests(self):
        with tempfile.TemporaryDirectory() as folder:
            worker = Path(folder)/"stub"
            worker.write_bytes(b"test")
            name = "Mechtitan Core"
            keys = {name: "NEO/249"}
            delta = {"SLD/1965": name, "SLD/1965☇": name}
            (worker.parent/"printings.tsv").write_text("header\n" + "".join(
                f"{k}\t{n}\n" for k,n in delta.items()), encoding="utf8")
            trial = dict(cards={name:"digest"}, checks={name:{}})
            seen = []
            with patch.object(replay_printings, "verify_faces") as opening:
                _, scope = replay_printings.grouped(delta, trial, worker, keys,
                                                     lambda n, spec: seen.append(keys[n]))
                opening.assert_called_once_with(worker, list(delta.items()))
            self.assertEqual(keys[name], "NEO/249")
            self.assertEqual(set(seen), delta.keys())
            self.assertEqual(scope["effects"], delta)
            self.assertEqual(scope["identities"], delta)
