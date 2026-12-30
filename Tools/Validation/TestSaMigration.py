"""Offline build/compatibility boundaries. No gameplay is asserted by these tests."""
import hashlib
import json
from pathlib import Path
import re
import runpy
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / 'Assets/Scripts'
TOOLS = ROOT / 'Tools'
sys.path[:0] = [str(TOOLS / 'SaBridge'), str(TOOLS / 'CardData')]
import MechanicCoverage as coverage
from catalog_reference import DATA

rules = runpy.run_path(str(TOOLS / 'CardData/Build-DeckEditorRules.py'))


class Coverage(unittest.TestCase):
    def test_partial_and_stale_checks_cannot_pass(self):
        identity = {'worker': 'v1', 'printings.tsv': 'cards'}
        jobs = ['a', 'b']
        good = dict(passed=True, unchanged=True, sha256=identity, expected=2,
                    exit_codes={'a': 0, 'b': 0})
        coverage.require_complete(good, identity, jobs)
        for bad in (dict(passed=False), dict(unchanged=False), dict(sha256={'worker': 'v2'}),
                    dict(expected=1), dict(exit_codes={'a': 0}), dict(exit_codes={'a': 0, 'c': 0}),
                    dict(exit_codes={'a': 0, 'b': 1})):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                coverage.require_complete({**good, **bad}, identity, jobs)

    def test_profile_binding(self):
        data = json.loads((TOOLS / 'SaBridge/approved_keywords.json').read_bytes())
        registered = set(data['cards'])
        self.assertEqual(sum(coverage.profile_groups(data, registered).values()), len(registered))
        with self.assertRaises(ValueError):
            coverage.profile_groups(data, set())
        del data['cards'][next(iter(registered))]
        with self.assertRaises(ValueError):
            coverage.profile_groups(data, registered)

    def test_archive_is_ui_only(self):
        fixtures = Path(__file__).with_name('Fixtures')
        jobs = json.loads((fixtures / 'ArchivedPresentation.json').read_bytes())['uiJobs']
        self.assertTrue(jobs)
        self.assertEqual(len(jobs), len({j['id'] for j in jobs}))
        for job in jobs:
            path = SCRIPTS / 'Editor' / (job['type'] + '.cs')
            self.assertRegex(path.read_text(encoding='utf-8-sig'),
                             r'public\s+static\s+void\s+' + re.escape(job['method']) + r'\s*\(')
            for item in job['inputs'] + [job['result']]:
                self.assertTrue(item.startswith(('.tools/', 'Tools/Validation/Reports/')))
                self.assertNotIn('..', Path(item).parts)
        rows = (fixtures / 'ArchivedViewReports.sha256').read_text(encoding='utf8').splitlines()
        self.assertTrue(rows)
        for row in rows:
            self.assertRegex(row, r'^[0-9a-f]{64}  \.tools/[^\\]+\.json$')
        self.assertNotIn('ArchivedPresentation', (TOOLS / 'SaBridge/MechanicCoverage.py').read_text(encoding='utf8'))


class Distribution(unittest.TestCase):
    def test_retired_demo_sources_and_preserved_evidence(self):
        manifest = Path(__file__).with_name('Fixtures') / 'ArchivedDemos.json'
        archive = json.loads(manifest.read_bytes())
        self.assertRegex(archive['revision'], r'^[0-9a-f]{40}$')
        for name in archive['retiredSources']:
            self.assertFalse((ROOT / name).exists(), name)
        for name, expected in archive['evidenceSha256Lf'].items():
            content = (ROOT / name).read_bytes().replace(b'\r\n', b'\n')
            self.assertEqual(hashlib.sha256(content).hexdigest(), expected, name)
            if name.endswith('/state-probes.json'):
                for file, digest in json.loads(content)['sourceSha256'].items():
                    key = Path(name).with_name(file).as_posix()
                    self.assertEqual(archive['retiredSources'][key], digest)

    def test_no_retired_engine_in_runtime(self):
        for folder in ('Tools/ForgeBridge', 'Tools/ForgeProof', 'ThirdParty/Forge'):
            self.assertFalse((ROOT / folder).exists(), folder)
        for folder in (DATA.parent, TOOLS / 'SaBridge/data', ROOT / 'ThirdParty/CardData'):
            for f in folder.rglob('*'):
                self.assertNotIn(f.suffix.lower(), {'.jar', '.java', '.class'}, f)
                self.assertNotIn(f.name.lower(), {'java.exe', 'jre', 'forgeruntime'}, f)
        build = (SCRIPTS / 'Editor/ClientBuildMenu.cs').read_text(encoding='utf8')
        self.assertIn('ThirdParty/CardData/LICENSE', build)
        self.assertTrue((ROOT / 'ThirdParty/CardData/LICENSE').is_file())
        launcher = (TOOLS / 'Server/Run-DedicatedServer.sh').read_bytes()
        self.assertNotIn(b'\r', launcher)
        self.assertNotIn(b'java', launcher.lower())
        self.assertIn(b'MTGBServer', launcher)
        for path in SCRIPTS.rglob('*.cs'):
            s = path.read_text(encoding='utf-8-sig')
            self.assertNotRegex(s, r'(Tools/Forge(?:Proof|Bridge)|ThirdParty/Forge)/', path)
            if path.name != 'LegacyClientRetirement.cs':
                self.assertNotIn('ForgeRuntime/', s, path)

    def test_frame_compatibility(self):
        view = (SCRIPTS / 'Networking/OnlinePlayerView.cs').read_text(encoding='utf8')
        self.assertIn('public DuelSeatView forge;', view)
        self.assertIn('"forge:" + source.name', (SCRIPTS / 'Data/PrintingCatalog.cs').read_text(encoding='utf8'))
        for path in (ROOT / 'Assets/Scenes').glob('IntegratedBattlefield*.unity'):
            scene = path.read_text(encoding='utf-8-sig')
            self.assertNotIn('Assembly-CSharp::Forge', scene)
            refs = re.findall(r'm_Script: \{fileID: 11500000, guid: (\w+), type: 3\}\s+'
                              r'm_Name: *\s+m_EditorClassIdentifier: Assembly-CSharp::(Duel\w+)', scene)
            self.assertTrue(refs, path)
            for guid, symbol in set(refs):
                meta, = SCRIPTS.rglob(symbol + '.cs.meta')
                self.assertIn('guid: ' + guid, meta.read_text(encoding='utf8'))


class DeckRules(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = json.loads(rules['RULES'].read_bytes())
        cls.names = {card['name'] for card in cls.data['cards']}
        cls.identity = json.loads((DATA / 'data.json').read_bytes())['catalogHash']

    def test_boundaries(self):
        cards = rules['validate'](self.data, self.names, self.identity)
        yes_no = {
            'Gyruda, Doom of Depths': ('Grizzly Bears', 'Shock'),
            'Jegantha, the Wellspring': ('Shock', 'Counterspell'),
            'Kaheera, the Orphanguard': ('Air Elemental', 'Grizzly Bears'),
            'Keruga, the Macrosage': ('Air Elemental', 'Shock'),
            'Lurrus of the Dream-Den': ('Grizzly Bears', 'Air Elemental'),
            'Obosh, the Preypiercer': ('Shock', 'Grizzly Bears'),
            'Zirda, the Dawnwaker': ('Mountain', 'Grizzly Bears'),
        }
        for name, (yes, no) in yes_no.items():
            bit = 1 << self.data['companions'].index(name)
            self.assertTrue(cards[yes]['companions'] & bit, name)
            self.assertFalse(cards[no]['companions'] & bit, name)
        self.assertEqual(cards['Thrasios, Triton Hero']['identity'], 18)
        self.assertIn('Tymna the Weaver', cards['Thrasios, Triton Hero']['partners'])
        self.assertIn('Candlekeep Sage', cards["Abdel Adrian, Gorion's Ward"]['partners'])
        self.assertFalse(cards['Jace, the Mind Sculptor']['commander'])
        self.assertTrue(cards['Jace, the Mind Sculptor']['brawl'])
        for name in ('Grist, the Hunger Tide', 'Shorikai, Genesis Engine'):
            self.assertTrue(cards[name]['commander'])
        self.assertEqual(cards['Transguild Courier']['identity'], 31)
        self.assertEqual(cards['Archangel Avacyn']['identity'], 9)
        self.assertIn('Counterspell', cards['Daxiver, Izzet Electromancer']['exemptions'])

    def test_bad_facts_are_rejected(self):
        for field, value in [('identity', 32), ('partners', ['missing']), ('companions', 1024),
                             ('exemptions', ['missing']), ('brawl', 1)]:
            rows = self.data['cards'].copy()
            rows[0] = {**rows[0], field: value}
            with self.subTest(field=field), self.assertRaises(ValueError):
                rules['validate']({**self.data, 'cards': rows}, self.names, self.identity)
        with self.assertRaises(ValueError):
            rules['validate'](self.data, self.names, 'other')


if __name__ == '__main__':
    unittest.main()
