"""Check independent arena boards and reject incomplete outcomes."""
from random import Random
import unittest

import lab_arena as arena


class TestArena(unittest.TestCase):
    def test_full_focus_cycle_and_distinct_boards(self):
        roles = (arena.TAX + arena.NONCREATURE_TAX + arena.NONCREATURE + arena.SPELL
                 + arena.ANTHEMS + arena.ENTER + arena.SUPPRESS)
        creature = "Types:Creature Bear\nManaCost:1 G\nPT:2/2\n"
        scripts = dict.fromkeys(roles, "")
        scripts.update({
            "bear": creature,
            "rock": "Types:Artifact\nManaCost:0\n",
            "watcher": creature + "T:Mode$ ChangesZoneAll | Destination$ Battlefield",
            "other cost": creature + "K:Impending:3:1 G",
            "other face": creature + "AlternateMode:Adventure",
            "conditional": creature + "T:Mode$ Always | TriggerZones$ Battlefield",
        })
        boards = list(arena.plans(Random(42), 30, scripts))
        self.assertEqual(list(arena.plans(Random(42), 30, scripts)), boards)
        self.assertEqual(len(boards), 30)
        seen = set()
        for i in range(0, len(boards), 3):
            self.assertEqual({b["cards"][0] for b in boards[i:i+3]}, {"bear", "rock", "watcher"})
        for board in boards:
            name, tax, *required = board["cards"]
            support = [tax, *required, *board["extras"]]
            if name == "watcher":
                self.assertIn(required[0], arena.SUPPRESS)
            else:
                self.assertEqual(required, [])
            self.assertEqual(len(support), len(set(support)))
            seen.add((name, tuple(sorted(support))))
        self.assertEqual(len(seen), len(boards))

    def test_receipt_needs_tax_entry_and_all_seats(self):
        cmd = dict(seats=4, spec=dict(cards=["bear", "Sphere of Resistance"], params={"creature": True}))
        expected = dict(permanent=["bear", 0, 0], oneShort=True, remaining=0,
                        cost=[0, 0, 0, 0, 1, 2], life=[20, 20, 20, 20],
                        suppressed=False, body=[2, 2, False])
        row = dict(stage="arena outcome", paths=[["card:5"]], expected=expected)
        self.assertTrue(arena.complete(cmd, row))
        for key in expected:
            partial = expected.copy()
            del partial[key]
            self.assertFalse(arena.complete(cmd, dict(row, expected=partial)))
        for change in (dict(life=[20, 20]), dict(cost=[0]*6), dict(oneShort=False),
                       dict(suppressed=True), dict(body=[None, None, False])):
            self.assertFalse(arena.complete(cmd, dict(row, expected=dict(expected, **change))))


if __name__ == "__main__":
    unittest.main()
