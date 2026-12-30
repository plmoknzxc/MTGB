import tempfile
import unittest
from pathlib import Path

from review_groups import read_rows, resume, write_rows
from review_probe import slow_table, observed
from review_isolated import classify, definition_name


class RoundTrip(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.base = Path(root.name)
        prior = self.base / "batch1"
        prior.mkdir()
        wave = self.base / "wave1"
        wave.mkdir()
        self.rows = [dict(编号=str(i), 英文名=f"Card {i}", 脚本指纹=str(i), 候选印刷标识=f"S/{i}")
                     for i in [0, 5, 19]]
        write_rows(wave/"input.csv", self.rows)
        write_rows(prior/"第1批逐牌核验.csv", [dict(self.rows[1], 引擎="SA")])
        self.pending = prior/"第1批分组剩余.csv"
        write_rows(self.pending, [dict(r, 引擎="Forge") for r in self.rows[::2]])

    def test_resume_never_renumbers_or_imports_old_results(self):
        resume(self.base, 2)
        self.assertEqual(read_rows(self.base/"wave2/input.csv"), self.rows[::2])
        resume(self.base, 2)

    def test_bad_partitions_and_edited_identity(self):
        for case in [[self.rows[0]], self.rows, [self.rows[0], self.rows[0]],
                     [self.rows[0], dict(self.rows[2], 候选印刷标识="S/4")]]:
            write_rows(self.pending, case)
            with self.assertRaises(ValueError):
                resume(self.base, 2)

    def test_prefix_names_are_sorted_like_the_runtime(self):
        definitions = ['Printing { token: None, name: "Ambush Wolf", zh: "" }',
                       'Printing { token: None, name: "Ambush", zh: "" }']
        self.assertEqual([definition_name(row) for row in sorted(definitions, key=definition_name)],
                         ["Ambush", "Ambush Wolf"])

    def test_public_appearance_cannot_override_failed_actions(self):
        row = dict(self.rows[0], 需复核的基础动作="")
        d = dict(row, 受检印刷="S/0", 隔离对局="已出场")
        self.assertEqual(classify(row, d), "待专项验证")
        self.assertEqual(classify(dict(row, 需复核的基础动作="zone0"), d), "基础动作复查")
        self.assertEqual(classify(row, dict(d, 隔离对局="中断")), "隔离中断")
        for change in (dict(受检印刷="S/1"), dict(脚本指纹="old"), dict(编号="5")):
            with self.assertRaises(ValueError):
                classify(row, dict(d, **change))

    def test_retry_is_not_original_evidence(self):
        data = {str(i):name for i,name in enumerate(["Mana Confluence", "Ornithopter",
                                                     "Plains", "Glorious Anthem", "Phyrexian Walker"])}
        self.assertIn("1 main S/7 12\n", slow_table("Expensive", "S/7", data))
        trace = [f'712 {side} 1 2 ' + '00'*32 + ' {"stack":["S/7"],"battlefield":[]}'
                 for side in ("normal", "reversed")]
        with self.assertRaises(ValueError):
            observed(trace, "S/7")
        self.assertEqual(observed(trace, "S/7", "712"), 2)
