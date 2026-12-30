import sys
import unittest
from pathlib import Path
from threading import Barrier

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from validate_runtime import run_profiles


class BatchTest(unittest.TestCase):
    def test_every_name_once_and_ordered_failures(self):
        checks = dict(zip("gfedcba", range(7)))
        for jobs in (1,4):
            seen = []
            barrier = Barrier(jobs,timeout=5)
            def verify(name,index):
                seen.append((name,index))
                if index<jobs:
                    barrier.wait()
                if index%3==0:
                    raise AssertionError("bad "+name)
            failed=run_profiles(checks,verify,jobs)
            self.assertCountEqual(seen,checks.items())
            self.assertEqual([n for n,_ in failed],list("gda"))
            for n,detail in failed:
                self.assertIn("bad "+n,detail)

    def test_parallelism_bounds(self):
        for jobs in (0,9):
            with self.assertRaises(ValueError):
                run_profiles({},None,jobs)
