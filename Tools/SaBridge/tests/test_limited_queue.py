from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from limited_queue import matchups


def gap(mode, seat, key, zone="main", count=4):
    return dict(mode=mode, seats=str(count), seat=str(seat), zone=zone, printing=key)


class LimitedQueueTests(unittest.TestCase):
    def test_full_seat_included_shared_keys_once_and_no_omniscience(self):
        rows = [gap("pick2", 1, "A"), gap("pick2", 2, "B", "side"),
                gap("pick2", 2, "A"), gap("pick2", 4, "C"),
                gap("omniscience-draft", 1, "D", count=8)]
        self.assertEqual(matchups(rows), [
            (1, "pick2", 4, 3, {"A"}),
            (2, "pick2", 4, 2, {"A", "B"}),
            (2, "pick2", 4, 4, {"A", "C"})])

    def test_complete_pairs_skipped(self):
        self.assertEqual(matchups([gap("pick2", 4, "B", "side")]), [(1, "pick2", 4, 4, {"B"})])
        self.assertEqual(matchups([]), [])
        with self.assertRaises(ValueError):
            matchups([gap("pick2", 5, "A")])

    def test_reprints_are_not_the_same_missing_key(self):
        rows = [gap("pick2", 1, "M12/27"), gap("pick2", 3, "M13/22")]
        pairs = matchups(rows)
        self.assertEqual(pairs[0][-1], {"M12/27"})
        self.assertEqual(pairs[-1][-1], {"M12/27", "M13/22"})
