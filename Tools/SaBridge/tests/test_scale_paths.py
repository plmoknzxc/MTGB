"""Reject partial scripts and preserve the exact reviewed cohort."""
from pathlib import Path
import sys
import unittest
import tempfile
from unittest.mock import patch
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import review_scale
from review_scale import candidates
from scale_paths import propose
from scenarios171 import profile


SPELL = """Name:Test Spell
ManaCost:X W B
Types:Sorcery
A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ X | SubAbility$ DBGain | SpellDescription$ CARDNAME deals X damage to any target. You gain X life.
SVar:DBGain:DB$ GainLife | Defined$ You | LifeAmount$ X
SVar:X:Count$xPaid
Oracle:Test Spell deals X damage to any target. You gain X life."""

AURA = r"""Name:Test Aura
ManaCost:2 G
Types:Enchantment Aura
K:Enchant:Creature
S:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddPower$ X | AddToughness$ X | Description$ Enchanted creature gets +1/+1 for each Forest you control.
SVar:X:Count$Valid Forest.YouCtrl
Oracle:Enchant creature\nEnchanted creature gets +1/+1 for each Forest you control."""


class ScaleTests(unittest.TestCase):
    def test_plans_are_not_admissions(self):
        self.assertEqual(propose(SPELL),["qty:paid.base:cast.DealDamage.any.gain"])
        self.assertEqual(propose(AURA),["qty:own.Forest.base:aura.attach.body.X.X.none"])
        self.assertIsNone(profile(SPELL))
        self.assertIsNone(profile(AURA))

    def test_chain_and_target_changes_are_not_folded(self):
        for old,new in [("X W B","W B"),("Defined$ You","Defined$ Opponent"),
                        ("LifeAmount$ X","LifeAmount$ 2"),("LifeAmount$ X","LifeAmount$ X | SubAbility$ Repeat"),
                        ("NumDmg$ X","NumDmg$ X | NumDmg$ 2"),("xPaid","CardsInYourHand"),
                        ("X W B","X X W B"),("DBGain:DB","Other:DB"),
                        ("SVar:X:","T:Mode$ Attacks\nSVar:X:"),("Oracle:","Oracle:Draw a card. ")]:
            with self.subTest(change=new),self.assertRaises(ValueError):
                propose(SPELL.replace(old,new))
        self.assertNotEqual(propose(SPELL.replace("Any","Creature")),propose(SPELL))

    def test_aura_requires_host_scope(self):
        for old,new in [("Creature.EnchantedBy","Creature"),("K:Enchant:Creature","K:Enchant:Land"),
                        ("AddPower$ X","AddPower$ X | AddKeyword$ Infect"),
                        ("Forest.YouCtrl","Forest.YouCtrl+untapped"),("K:Enchant","K:Convoke\nK:Enchant")]:
            with self.subTest(change=new),self.assertRaises(ValueError):
                propose(AURA.replace(old,new))

    def test_response_probe_rejects_stale_evidence(self):
        rows = [dict(英文名="Test Counter", 编号="1", 脚本指纹="original")]
        scripts = {"Test Counter": "ManaCost:X U\nA:SP$ Counter | TargetType$ Spell"}
        with tempfile.TemporaryDirectory() as root, patch.object(review_scale, "BASE", Path(root)), \
                patch.object(review_scale, "cohort_inputs", return_value=(rows, scripts)), \
                patch.object(review_scale.subprocess, "run") as run:
            ext = Path(root) / "wave181" / "extended"
            ext.mkdir(parents=True)
            (ext / "diagnostic.tsv").write_bytes(b"fixture")
            (ext / "isolated.exe").write_bytes(b"fixture")
            for rc, out, err, expected in [
                (0, '["cancel"]', "", "仅可取消"),
                (1, "", "没有能支付的 X 值", "未列出合法"),
                (0, '["cancel","target:1"]', "", "需另验证结算"),
            ]:
                run.return_value = SimpleNamespace(returncode=rc, stdout=out, stderr=err)
                results = review_scale.responses(181, 1)
                self.assertIn(expected, results["Test Counter"])
                self.assertEqual(results, review_scale.responses(181, 0))
            self.assertEqual(run.call_count, 3)
            (ext / "isolated.exe").write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "Stale X probe"):
                review_scale.responses(181, 0)

    def test_filter_and_duplicates(self):
        def row(name,known):
            return dict(结构解析="已拆分",组件数="3",可参照组件数=str(known),引擎="Forge",
                        中文名=name,英文名=name,脚本指纹="sha",候选印刷标识="ABC/2",结果="test",后续处理="x")
        rows=[row("one",3),row("two",2),row("three",1),dict(row("four",3),结构解析="需扩展")]
        self.assertEqual([r["英文名"] for r in candidates(rows)],["one","two"])
        for extra in [row("one",3),row("five",4),dict(row("six",2),引擎="SA")]:
            with self.assertRaises(ValueError):
                candidates(rows+[extra])
