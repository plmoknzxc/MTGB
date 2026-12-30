"""A new keyword combination must be tied to the reviewed script and fixture."""
from pathlib import Path
import sys
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pairs167
import pairs168


class PairedModes(unittest.TestCase):
    def test_pinned_identity(self):
        self.assertFalse(set(pairs167.CASES) & set(pairs168.CASES))
        self.assertEqual(len({i for sha,i in pairs168.CASES.values()}),len(pairs168.CASES))
        for name,(sha,i) in pairs168.CASES.items():
            self.assertRegex(sha, "^[0-9a-f]{64}$")
            with self.subTest(name=name), self.assertRaises(ValueError):
                pairs168.profile("Name:"+name+"\nK:Madness:B")

    def test_unreviewed_combination_is_not_admitted(self):
        self.assertIsNone(pairs168.profile("Name:Trial\nK:Ward:2\nK:Cascade"))
