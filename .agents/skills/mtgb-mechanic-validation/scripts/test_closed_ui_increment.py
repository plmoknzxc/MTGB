"""Verify audited reuse of UI consumers without requiring a private .tools tree."""
import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import summarize_remaining as report


class ClosedIncrementTests(unittest.TestCase):
    def write(self, name, value):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        text = value if isinstance(value, str) else json.dumps(value)
        path.write_text(text, encoding='utf-8')
        return dict(path=name, sha256=hashlib.sha256(path.read_bytes()).hexdigest())

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        engine = self.write('engine.json', dict(jobs=[]))
        ui = self.write('ui.json', dict(jobs=[dict(id='existing-ui')]))
        evidence = self.write('increment.txt', 'PASS checked outcome')
        self.increment = dict(job='existing-ui', evidence=evidence)
        self.job = dict(id='existing-ui', result=evidence['path'])
        self.closed = dict(id='closed', originalPlanRow=dict(id='closed', boundary='effect'),
                           nativeTargets=['engine/outcome'], uiTargets=[],
                           uiIncrements=[self.increment], audit=self.write('audit.txt', 'reviewed'))
        case = dict(arg='outcome', assertions=['resolved'])
        self.manifest = dict(jobs=[dict(id='engine', cases=[case])])
        native = dict(job='engine', case='outcome', assertionHash=report.digest(case['assertions']),
                      evidence=self.write('native.json', dict(case='outcome', result='PASS')))
        self.batch = dict(id='review', evidence=[copy.deepcopy(evidence)])
        self.ledger = dict(baselineEngine=engine['path'], baselineEngineEvidence=engine,
                           baselineUnity=ui['path'], baselineUnityEvidence=ui,
                           nativeTargets=[native], uiTargets=[], partialPackages=[],
                           closedPackages=[self.closed], regressionBatches=[self.batch])

    def run_check(self):
        self.write('references/verified-progress.json', self.ledger)
        self.write('Tools/Validation/Fixtures/ArchivedMechanismPlan.json', dict(uiJobs=[self.job]))
        with patch.object(report, 'SKILL', self.root):
            return report.verified_progress(self.root, self.manifest, [])

    def test_increment_closes_without_ui_first(self):
        result = self.run_check()
        self.assertEqual(result['uiTargets'], [])
        self.assertEqual(result['closedPackages'][0]['uiIncrements'], [self.increment])

    def test_missing_audit_rejected(self):
        self.ledger['regressionBatches'].clear()
        with self.assertRaisesRegex(ValueError, 'lacks registered audit'):
            self.run_check()

    def test_unknown_ui_job_rejected(self):
        self.increment['job'] = 'not-registered'
        with self.assertRaisesRegex(ValueError, 'lacks registered audit'):
            self.run_check()

    def test_duplicate_increment_rejected(self):
        self.closed['uiIncrements'].append(copy.deepcopy(self.increment))
        with self.assertRaisesRegex(ValueError, 'Duplicate closed UI increment'):
            self.run_check()

    def test_changed_hash_rejected_even_if_audit_claims_it(self):
        self.increment['evidence']['sha256'] = '0' * 64
        self.batch['evidence'] = [copy.deepcopy(self.increment['evidence'])]
        with self.assertRaisesRegex(ValueError, 'incomplete or changed'):
            self.run_check()

    def test_non_pass_rejected_even_with_matching_hash(self):
        proof = self.write('increment.txt', 'RUNNING')
        self.increment['evidence'] = proof
        self.batch['evidence'] = [copy.deepcopy(proof)]
        with self.assertRaisesRegex(ValueError, 'incomplete or changed'):
            self.run_check()


if __name__ == '__main__':
    unittest.main()
