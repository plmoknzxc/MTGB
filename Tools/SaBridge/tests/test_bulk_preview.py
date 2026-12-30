"""Batch planning and accounting boundaries. Never write to an installed batch."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bulk_preview as bp
import scenarios171


SCRIPT = """Name:Demo
ManaCost:1 U
Types:Sorcery
A:SP$ Draw | NumCards$ 2 | SpellDescription$ Draw two cards.
Oracle:Draw two cards."""


class WholeCards(unittest.TestCase):
    def test_unregistered_real_compiler(self):
        with patch("modular.localized", return_value={"Demo":"抓两张牌。"}):
            entry, spec = bp.preflight(SCRIPT)
            self.assertEqual(spec["paths"], entry[1])
            self.assertEqual(spec["trigger"], "抓两张牌。")
            self.assertIsNone(scenarios171.profile(SCRIPT))
            with self.assertRaises(ValueError):
                scenarios171.preview_component(SCRIPT+" ",entry)
            with self.assertRaises(ValueError):
                bp.preflight(SCRIPT+"\nT:Mode$ Unknown | Execute$ Unknown")

    def test_missing_localization_fails_closed(self):
        with patch("modular.localized", return_value={"Demo":"Draw two cards."}):
            with self.assertRaisesRegex(ValueError,"Missing text"):
                bp.preflight(SCRIPT)

    def test_unknown_sibling_never_generates_plan(self):
        paths=[("0","draw",({"modes":[0],"targets":[]},{})), ("1","unknown",None)]
        with patch.object(bp.matrix,"proposals",return_value=paths):
            keys,gaps=bp.matrix_status(SCRIPT)
            self.assertEqual(len(keys),1)
            self.assertEqual(gaps,{"unknown"})
            with patch("modular.localized",return_value={"Demo":"抓两张牌。"}):
                with self.assertRaisesRegex(ValueError,"分支未覆盖"):
                    bp.interaction_plan(SCRIPT,keys)

    def test_modes_preserve_empty_group_and_zero_cost_index(self):
        script=SCRIPT.replace("A:SP$ Draw | NumCards$ 2","A:SP$ Charm | Choices$ One,Two")
        paths=[(str(i),"draw",({"modes":[i],"targets":[[]],"reject":[["modes",[]]],
                                "additional":0},{})) for i in (0,1)]
        with patch.object(bp.matrix,"proposals",return_value=paths), patch(
                "modular.localized",return_value={"Demo":"选择一项\n• 抓牌。\n• 弃牌。"}):
            keys,gaps=bp.matrix_status(script)
            self.assertFalse(gaps)
            draft=bp.interaction_plan(script,keys)
            self.assertEqual(draft["labels"],["抓牌。","弃牌。"])
            self.assertEqual(set(draft["needs"]),{"多目标","模式选择","额外费用"})
            for step in draft["paths"].values():
                self.assertEqual(step["inputs"]["targets"],[[]])
                self.assertEqual(step["inputs"]["additional"],0)
            with self.assertRaisesRegex(ValueError,"缺少路径证据"):
                bp.interaction_plan(script,set(list(keys)[:1]))
            with patch("modular.localized",return_value={"Demo":"• 选项一"}):
                with self.assertRaisesRegex(ValueError,"中文模式"):
                    bp.interaction_plan(script,keys)

    def test_missing_and_stale_evidence(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder=Path(tmp)
            cache=folder/"checks.json"
            self.assertFalse(bp.verified_cache(folder,{}))
            cache.write_bytes(bp.encode(dict(signature={"r":"1"},scope="diagnostic_only",ok=["a"])))
            self.assertEqual(bp.verified_cache(folder,{"r":"1"}),{"a"})
            self.assertFalse(bp.verified_cache(folder,{"r":"2"}))
            (folder/"bulk").mkdir()
            (folder/"bulk"/"probe-evidence.json").write_bytes(bp.encode(dict(
                signature={"r":"1"},scope="diagnostic_only",ok=["b"],failed=["a"])))
            self.assertEqual(bp.verified_cache(folder,{"r":"1"}),{"b"})

    def test_one_failed_path_rejects_only_its_parent(self):
        tasks={k:({},{"ok":True},name) for k,name in zip("abc",["one","one","two"])}
        records=[dict(id=k,actual={"ok":k!="b"}) for k in tasks]
        failures=bp.assess(tasks,records)
        self.assertEqual(list(failures),["one"])
        self.assertEqual(list(failures["one"]),["b"])
        for invalid in (records[:-1],records[::-1],records+[records[0]]):
            with self.assertRaises(ValueError):
                bp.assess(tasks,invalid)

    def test_combinations_count_complete_names_once(self):
        plans=[dict(name=n,needs=list(n),paths={"k":1}) for n in ("A","B","AB")]
        rows={p["name"]:{"候选印刷":2} for p in plans}
        summary=list(bp.bundles(plans,rows))
        self.assertEqual([r["涉及整牌"] for r in summary],[1,1,3])
        self.assertEqual(summary[-1]["候选印刷"],6)

    def test_wrong_candidate_source_stops_planning(self):
        c=dict(name="Demo",zh="测试",status="candidate",probe="loaded",script_sha256="x",
               prints={"A/1":"outside_batch"})
        with self.assertRaisesRegex(ValueError,"candidate identity"):
            bp.plan_cards([c],{"Demo":SCRIPT},set(),[])
