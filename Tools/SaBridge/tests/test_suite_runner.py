import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import suite_runner


class ResumableTests(unittest.TestCase):
    def test_inventory_counts_and_ignored_tests(self):
        log = b"test a ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;"
        self.assertTrue(suite_runner.passed(["a"], log))
        self.assertFalse(suite_runner.passed(["b"], log))
        self.assertFalse(suite_runner.passed(["a"], log.replace(b"0 ignored", b"1 ignored")))
        self.assertFalse(suite_runner.passed(["a", "b"], log))

    def test_only_complete_identical_groups_are_reused(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            plan = root / "plan"
            plan.write_bytes(b"123")
            env = dict(MTGB_SA_TRIAL=str(plan), MTGB_SA_ATLAS_FRAMES=str(root / "out"))
            rows = []
            for name in ["mtgb-sa", "catalog_suite"]:
                path = root / name
                path.write_bytes(name.encode())
                rows.append(json.dumps(dict(reason="compiler-artifact", target=dict(name=name),
                                            executable=str(path), profile=dict(test=True))))
            ran = []

            def invoke(cmd, **kwargs):
                if cmd[0] == "cargo":
                    return subprocess.CompletedProcess(cmd, 0, "\n".join(rows).encode())
                name = cmd[-1]
                ran.append(name)
                output = f"test {name} ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;"
                return subprocess.CompletedProcess(cmd, 0, output.encode(), b"evidence")

            def listing(exe, _env):
                if exe.name == "mtgb-sa":
                    return ["four_seats::audit", "atlas_resolution"]
                return ["catalog"]

            def run():
                ran.clear()
                result = suite_runner.run(["cargo"], env, root, 1)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stderr.count(b"evidence"), 3)
                return set(ran)

            with patch.object(suite_runner, "inventory", listing), patch("subprocess.run", invoke):
                always = {"four_seats::audit", "atlas_resolution"}
                self.assertEqual(run(), always | {"catalog"})
                self.assertEqual(run(), always)
                (root / "rust-tests/catalog_suite-000.stderr").write_bytes(b"incorrect")
                self.assertEqual(run(), always | {"catalog"})
                plan.write_bytes(b"other trial")
                self.assertEqual(run(), always | {"catalog"})
                (root / "catalog_suite").write_bytes(b"new binary")
                self.assertEqual(run(), always | {"catalog"})
