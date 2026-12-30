import json
from pathlib import Path
from unittest.mock import patch
import sys
import tempfile
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from validate_runtime import ProfileCheckpoint, prioritize_profiles, profile_identity, run_profiles


class CheckpointTests(unittest.TestCase):
    def test_shared_paths_first_without_reusing_results_between_cards(self):
        checks = {
            "regular": {"kind": "Entry", "lane": "spell"},
            "same route": {"kind": "Entry", "lane": "spell"},
            "new target": {"kind": "Entry", "lane": "spell", "target": "land"},
            "new lane": {"kind": "Entry", "lane": "trigger"},
            "search": {"event": "zone_windows", "target": "SearchCast"},
            "cascade": {"event": "keyword_choice", "target": "Cascade"},
        }
        ordered = prioritize_profiles(checks)
        self.assertEqual(ordered, checks)
        self.assertEqual(list(ordered), [
            "search", "cascade", "regular", "new target", "new lane", "same route"
        ])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "run.json"
            checkpoint = ProfileCheckpoint(path, "ordered", checks)
            checkpoint.passed.add("regular")
            visited = []
            self.assertEqual(run_profiles(ordered, lambda name, _: visited.append(name), 1, checkpoint), [])
            self.assertEqual(visited, [name for name in ordered if name != "regular"])
            self.assertEqual(ProfileCheckpoint(path, "ordered", checks).passed, set(checks))

    def test_failure_is_reported_before_the_next_progress_block(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "progress.jsonl"

            def probe(name, _):
                if name == "first":
                    raise AssertionError("missing payment")

            with patch.dict("os.environ", MTGB_SA_PROFILE_PROGRESS=str(path)):
                failures = run_profiles({"first": {}, "next": {}}, probe, 1)
            progress = [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()]
            self.assertEqual([row["done"] for row in progress], [1, 2])
            self.assertIn("missing payment", progress[0]["detail"])
            self.assertEqual(progress[-1]["failed"], ["first"])
            self.assertEqual([name for name, _ in failures], ["first"])

    def test_retry_only_successes_are_reused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "run.json"
            checks = {"a": 1, "b": 2, "c": 3}
            runs = []
            def check(name, spec):
                runs.append(name)
                if name == "b" and runs.count("b") == 1:
                    raise AssertionError("retry")
            checkpoint = ProfileCheckpoint(path, "sample", checks)
            self.assertEqual([x[0] for x in run_profiles(checks, check, 1, checkpoint)], ["b"])
            checkpoint = ProfileCheckpoint(path, "sample", checks)
            self.assertEqual(checkpoint.passed, {"a", "c"})
            self.assertEqual(run_profiles(checks, check, 1, checkpoint), [])
            self.assertEqual(runs, ["a", "b", "c", "b"])
            self.assertEqual(ProfileCheckpoint(path, "sample", checks).passed, set(checks))
            self.assertFalse(ProfileCheckpoint(path, "different", checks).passed)
            self.assertFalse(ProfileCheckpoint(path, "sample", {"b":2}).passed)
            path.write_bytes(path.read_bytes()[:-2])
            self.assertFalse(ProfileCheckpoint(path, "sample", checks).passed)

    def test_interruption_cannot_pass_an_unfinished_case(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "run.json"
            checks = {str(n): n for n in range(105)}
            def interrupt(_, n):
                if n == 101:
                    raise KeyboardInterrupt
            with self.assertRaises(KeyboardInterrupt):
                run_profiles(checks, interrupt, 1, ProfileCheckpoint(path, "a", checks))
            checkpoint = ProfileCheckpoint(path, "a", checks)
            self.assertEqual(checkpoint.passed, set(list(checks)[:100]))
            todo = []
            self.assertEqual(run_profiles(checks, lambda n, _:todo.append(n), 1, checkpoint), [])
            self.assertEqual(todo, list(checks)[100:])

    def test_change_in_either_binary_or_trial_or_code_invalidates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            trial, worker = root / "trial", root / "worker"
            paths = [trial, worker, root / "printings.tsv", root / "test.py", root / "rows.jsonl"]
            for path in paths:
                path.write_bytes(b"initial")
            old = profile_identity(trial, worker, root)
            for path in paths:
                path.write_bytes(b"replacement")
                self.assertNotEqual(old, profile_identity(trial, worker, root))
                path.write_bytes(b"initial")
                self.assertEqual(old, profile_identity(trial, worker, root))


if __name__ == "__main__":
    unittest.main()
