import json
from pathlib import Path
import sys
import unittest
from tempfile import TemporaryDirectory

import hashlib

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))
import migration
import review_isolated
import review_matrix
import scenarios171
import zone_corrections


class Batch177(unittest.TestCase):
    def test_reviewed_paths(self):
        cases = json.loads((HERE / 'scenarios177.json').read_bytes())
        self.assertEqual(116, len(cases))
        for name, (sha, paths) in cases.items():
            self.assertRegex(sha, '^[0-9a-f]{64}$')
            self.assertTrue(paths)
            self.assertEqual(len(set(paths)), len(paths), name)
            self.assertEqual([sha, paths], scenarios171.CASES[name])
        self.assertEqual(['own:s:Flying', 'attack:s:life2'], cases['Shuttle Ace'][1])
        self.assertEqual(['swing:s:FirstStrike'], cases['Spirit of the Night'][1])
        self.assertIn('attack:s:spend2,tk1.c_1_1_a_servo', cases['Aether Chaser'][1])
        charge = [p for _, p in cases.values() if 'mana:s:WUBRG,charge' in p]
        self.assertCountEqual([p[0] for p in charge], [f'mana:s:{color},base' for color in 'WUBRG'])
        name = 'Screams from Within'
        self.assertEqual(cases[name], [zone_corrections.PATCHES[name][0],
                                       ['host:s:stat-1/-1,reattach']])
        with self.assertRaises(ValueError):
            zone_corrections.corrected(name, 'Name:' + name)

    def test_regeneration_requires_the_correct_recipient(self):
        def missing(recipient, witness):
            script = f"A:AB$ Regenerate | Cost$ G | Defined$ {recipient} | SpellDescription$ Regenerate."
            return list(migration.missing_mechanic_cases([dict(
                name="test", status="active", features=migration.features(script), cases=[witness])]))

        self_case = "catalog_batch::self_regeneration"
        aura_case = "catalog_modular::event_and_effects"
        self.assertTrue(missing("Self", aura_case))
        self.assertFalse(missing("Self", self_case))
        self.assertTrue(missing("Enchanted", self_case))
        self.assertFalse(missing("Enchanted", aura_case))

    def test_token_templates(self):
        line = 'Printing { pump: None, token: Some(TokenSpec { key: "servo", script: "x", rule: "old", child: None }), name: "old" }'
        lookup = review_isolated.simple_tokens
        self.assertEqual({'servo': 'Some(TokenSpec { key: "servo", script: "x"'},
                         lookup([line, line.replace('old', 'new')]))
        self.assertEqual({}, lookup([line, line.replace('"x"', '"y"')]))
        self.assertEqual({}, lookup([line.replace('child: None', 'child: Some(other)')]))

    def test_shared_field_does_not_drop_a_repeated_ability(self):
        scripts = {"Reference": "Name:Reference\nK:Flying", "Candidate": "Name:Candidate\nK:Flying\nK:Flying"}
        pending = [dict(编号=1, 英文名="Candidate", 中文名="候选", 匹配字段="keyword Flying",
                        隔离对局="中断", 下一步="独立验证")]
        passed = [dict(英文名="Reference", 脚本指纹=hashlib.sha256(scripts["Reference"].encode()).hexdigest())]
        [row] = review_isolated.compare_fields(pending, passed, scripts)
        self.assertEqual(row["本牌多出的字段"], "keyword Flying")
        self.assertEqual(row["隔离对局"], "中断")
        self.assertNotIn("引擎", row)
        scripts["Reference"] += "\nK:Haste"
        with self.assertRaises(ValueError):
            list(review_isolated.compare_fields(pending, passed, scripts))

    def test_interrupted_pair_requires_original_deck(self):
        from review_groups import read_rows, write_rows
        with TemporaryDirectory() as root:
            base = Path(root)
            previous = base / "batch176"
            previous.mkdir()
            (base / "batch177").mkdir()
            ext = base / "wave177" / "extended"
            ext.mkdir(parents=True)
            worker = ext / "isolated.exe"
            worker.write_bytes(b"sandbox")
            cards = {"A/1":"Test", "L/1":"Mana Confluence", "B/1":"Runeclaw Bear", "M/1":"Memnite"}
            (ext / "diagnostic.tsv").write_text("".join(f"{k}\t{v}\n" for k,v in cards.items()))
            write_rows(previous / "第176批分组剩余.csv",
                       [dict(编号="2", 英文名="Test", 候选印刷标识="A/1", 引擎="Forge")])
            [(deck, key)] = review_matrix.followups(["Test"], cards)
            self.assertEqual("A/1", key)
            for folder in (ext / "probe", ext / "recheck-819"):
                folder.mkdir()
                (folder / "deck1.tsv").write_text(deck)
                (folder / "probes.jsonl").write_text(json.dumps(dict(
                    name="Test", index=1, worker=hashlib.sha256(worker.read_bytes()).hexdigest(),
                    status=1, err="purpose: TriggerTargets")))
            review_isolated.recheck(base,177)
            [row] = read_rows(base / "batch177" / "第177批中断复现.csv")
            self.assertEqual(row["独立复测"], "同类中断")
            (ext / "recheck-819" / "deck1.tsv").write_text(deck.replace("12", "11"))
            with self.assertRaises(ValueError):
                review_isolated.recheck(base,177)

    def test_slow_sample_is_deterministic(self):
        rows = dict(enumerate(['Mana Confluence', 'Plains', 'Swamp', 'Memnite', 'Spirit of the Night']))
        rows = {str(k): v for k, v in rows.items()}
        [(deck, watch)] = review_matrix.slow_followups({'Spirit of the Night'}, rows)
        self.assertEqual('4', watch)
        self.assertIn('1 main 4 12\n', deck)
        self.assertIn('2 main 1 35\n', deck)
