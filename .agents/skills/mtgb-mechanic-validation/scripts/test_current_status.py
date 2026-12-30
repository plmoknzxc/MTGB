"""Exercise the skill's live/archived split without launching games."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import summarize_remaining as report


class CurrentStatusTests(unittest.TestCase):
    def invoke(self, *args):
        output = StringIO()
        with patch.object(sys, 'argv', ['summary', *map(str, args)]), redirect_stdout(output):
            self.assertEqual(report.main(), 0)
        return output.getvalue()

    def test_live_inventory_preserves_existing_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name in ('remaining-plan.json', 'coverage.json', 'sa-inventory.json'):
                (folder / name).write_bytes(b'prior')
            with patch.object(report, 'summarize', side_effect=AssertionError):
                body = json.loads(self.invoke('--check', '--output-dir', folder))
            self.assertTrue(all(p.read_bytes() == b'prior' for p in folder.iterdir()))
            self.assertEqual(body['migration']['status'], 'complete')
            plan = body['inventory']
            self.assertEqual(plan['result'], 'inventory')
            self.assertTrue(plan['suites'])
            self.assertEqual(plan['profiles'], sum(plan['groups'].values()))
            self.assertGreaterEqual(plan['ordinary'], plan['names'])
            self.assertIn('printings.tsv', plan['sha256'])
            with patch.object(report, 'current_summary', return_value=body):
                self.invoke('--output-dir', folder)
            self.assertEqual(report.read_json(folder / 'sa-inventory.json'), body)
            self.assertEqual((folder / 'remaining-plan.json').read_bytes(), b'prior')
            self.assertEqual((folder / 'coverage.json').read_bytes(), b'prior')

    def test_failure_never_falls_back(self):
        with patch.object(report.subprocess, 'run', side_effect=subprocess.CalledProcessError(1, 'inventory')), \
                patch.object(report, 'summarize') as archive:
            with self.assertRaises(subprocess.CalledProcessError):
                self.invoke('--check')
            archive.assert_not_called()

    def test_rejects_prior_run_as_inventory(self):
        with patch.object(report.subprocess, 'run'), patch.object(report, 'read_json', return_value={'result': 'passed'}):
            with self.assertRaises(ValueError):
                self.invoke('--check')

    def test_historical_requires_opt_in(self):
        old = {'summary': {'sourceChanges': []}}
        with patch.object(report, 'summarize', return_value=(old, [])) as archive, \
                patch.object(report, 'current_summary') as live:
            self.invoke('--historical', '--check')
            archive.assert_called_once()
            live.assert_not_called()


if __name__ == '__main__':
    unittest.main()
