"""Regression boundaries for reusable components and whole-card cases."""
import json
from pathlib import Path
from types import SimpleNamespace
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import component_lab as lab


CHAIN = r"""Name:Test
ManaCost:1 U
Types:Instant
A:SP$ Draw | NumCards$ 1 | SubAbility$ Second | SpellDescription$ Draw a card, then gain life equal to your hand size.
SVar:Second:DB$ GainLife | Defined$ You | LifeAmount$ X
SVar:X:Count$CardsInYourHand
Oracle:Draw a card, then gain life equal to your hand size."""


def compile_scripts(*scripts):
    by_name = {s.splitlines()[0][5:]: s for s in scripts}
    cards = [dict(status="candidate", name=n, zh="测试", script_sha256=lab.sha(s.encode()))
             for n,s in by_name.items()]
    return lab.compile_all(cards, by_name)


class Components(unittest.TestCase):
    def test_recompute_after_draw(self):
        rows, cases = compile_scripts(CHAIN)
        samples = cases[rows["Test"]["complete"]]["samples"]
        self.assertEqual([s["players"][0] for s in samples],
                         [[51,1,47,1,0],[52,2,47,1,0],[54,4,47,1,0]])

    def test_subtrees_reused_only_inside_scope(self):
        other = CHAIN.replace("Name:Test", "Name:Other").replace("ManaCost:1 U","ManaCost:3 U")
        rows, _ = compile_scripts(CHAIN,other)
        self.assertEqual(rows["Test"]["links"], rows["Other"]["links"])
        self.assertNotEqual(rows["Test"]["complete"],rows["Other"]["complete"])
        for change in ["K:Flash", "SVar:Unknown:Count$CardsInYourHand",
                       "A:SP$ Draw | NumCards$ 1"]:
            rows, _ = compile_scripts(CHAIN.replace("Oracle:",change+"\nOracle:"))
            self.assertFalse(rows["Test"]["complete"])
            self.assertTrue(rows["Test"]["links"])

    def test_refuse_ambiguous_and_conditional_results(self):
        for old,new in [("Second:DB", "Nothing:DB"),("NumCards$ 1","NumCards$ 1 | NumCards$ 2"),
                        ("LifeAmount$ X","LifeAmount$ X | ConditionPresent$ Artifact.YouCtrl"),
                        ("LifeAmount$ X","LifeAmount$ X | SubAbility$ Second"),
                        ("CardsInYourHand","CardsInYourHand/Times.4"),
                        ("Oracle:","Oracle:Discard a card. ")]:
            with self.subTest(change=new):
                rows, _ = compile_scripts(CHAIN.replace(old,new))
                self.assertFalse(rows["Test"]["complete"])

    def test_reject_stale_and_isolated(self):
        rows, cases = compile_scripts(CHAIN)
        case = cases[rows["Test"]["complete"]]
        proof = lab.snapshot(case)
        self.assertEqual(lab.reviewed(CHAIN,proof),["components:"+case["id"]])
        with self.assertRaises(ValueError):
            lab.snapshot(cases[rows["Test"]["links"][0]["id"]])
        proof["samples"][0]["players"][0][0] = 49
        with self.assertRaises(ValueError):
            lab.reviewed(CHAIN,proof)

    def test_activated_ability_is_not_the_whole_card(self):
        script = """Name:Subject
ManaCost:G
Types:Creature Elf
PT:1/1
S:Mode$ Continuous | Affected$ Card.Self | AddPower$ 1 | AddToughness$ 1 | IsPresent$ Forest.YouCtrl | Description$ Test
A:AB$ Pump | Cost$ G | Defined$ Self | NumAtt$ +1 | SpellDescription$ Test
Oracle:Test"""
        rows,cases = compile_scripts(script)
        row = rows["Subject"]
        self.assertFalse(row["complete"])
        off,on = cases[row["real"][0]]["samples"]
        self.assertEqual(off["pieces"]["source"]["pt"], [2,1])
        self.assertEqual(on["pieces"]["source"]["pt"], [3,2])
        self.assertEqual(on["pieces"]["source"]["end"], [2,2])
        self.assertNotIn("Forest", off["fixture"]["players"][0]["battlefield"])

    def test_unchanged_results_carry_over_but_newer_failures_win(self):
        rows,cases = compile_scripts(CHAIN)
        ident = rows["Test"]["complete"]
        case = {ident:cases[ident]}
        with tempfile.TemporaryDirectory() as tmp, patch.object(lab.subprocess,"run") as run:
            path = Path(tmp)
            success = dict(id=ident,done=3,error=None)
            doc = dict(signature="same",records={ident:success})
            prior = path/"prior.json"
            prior.write_text(json.dumps(doc))
            self.assertEqual(lab.execute("unused",path,case,"same",prior)[ident],success)
            run.assert_not_called()
            success.update(error="failed",done=0)
            (path/"results.json").write_text(json.dumps(doc))
            run.return_value = SimpleNamespace(stdout=json.dumps(success).encode())
            self.assertEqual(lab.execute("unused",path,case,"same",prior)[ident]["error"],"failed")
            run.assert_called_once()

    def test_union_targets_keep_every_controller(self):
        spell = """Name:Filter
ManaCost:G
Types:Instant
A:SP$ Destroy | ValidTgts$ Artifact,Enchantment | SubAbility$ Gain | SpellDescription$ Test.
SVar:Gain:DB$ GainLife | Defined$ TargetedController | LifeAmount$ 4
Oracle:Test."""
        rows, cases = compile_scripts(spell)
        trials = cases[rows["Filter"]["complete"]]["samples"]
        self.assertEqual({(c["object"]["title"],c["target"]) for c in trials},
                         {(v,s) for v in ("Bone Saw","Fervor") for s in ("mine","foe")})
        for trial in trials:
            self.assertEqual(trial["object"]["zone"],"Graveyard")
            self.assertEqual(trial["players"][int(trial["target"]=="foe")][0],54)
        rows,_ = compile_scripts(spell.replace("Artifact,Enchantment","Artifact,Planeswalker"))
        self.assertFalse(rows["Filter"]["complete"])

    def test_preserve_payment_and_token_identity(self):
        spell = r"""Name:Test
ManaCost:1 R
Types:Instant
A:SP$ Token | Cost$ 1 R Discard<1/Card> | TokenAmount$ 2 | TokenOwner$ You | TokenTapped$ True | TokenScript$ r_1_1_goblin | SpellDescription$ Test.
Oracle:As an additional cost to cast this spell, discard a card.\nTest."""
        rows,cases = compile_scripts(spell)
        plan = cases[rows["Test"]["complete"]]
        sample, = plan["samples"]
        self.assertEqual(sample["created"],dict(key="r_1_1_goblin",seat=0,tapped=True,n=2))
        self.assertEqual(sample["players"][0],[50,0,48,2,0])
        self.assertEqual(sample["paidCard"],"Forest")
        for old,new in [("Cost$ 1","Cost$ 3"),("Discard<1","Discard<2"),
                        ("r_1_1_goblin","unknown"), ("discard a card","discard a land card"),
                        ("TokenOwner$ You","TokenOwner$ Each")]:
            rows,_ = compile_scripts(spell.replace(old,new))
            self.assertFalse(rows["Test"]["complete"],new)

    def test_repeat_trigger_stays_partial(self):
        card = """Name:Subject
ManaCost:W
Types:Creature Cat
PT:2/2
T:Mode$ LifeGained | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ Add | TriggerDescription$ Test
SVar:Add:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1
Oracle:Test"""
        rows,cases = compile_scripts(card)
        self.assertFalse(rows["Subject"]["complete"])
        key, = rows["Subject"]["real"]
        sample, = cases[key]["samples"]
        self.assertEqual([(v[0],v[4]) for v in sample["steps"]],[(55,1),(55,1),(60,2)])
        rows,_ = compile_scripts(card.replace("ValidPlayer$ You","ValidPlayer$ Opponent"))
        self.assertFalse(rows["Subject"]["real"])

    def test_dependent_steps_keep_artifact_and_revalidate_source(self):
        script = r"""Name:Subject
ManaCost:2 R
Types:Creature Human
PT:2/2
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Make | TriggerDescription$ Make one.
SVar:Make:DB$ Token | TokenScript$ c_1_1_a_thopter_flying | TokenOwner$ You
A:AB$ Pump | Cost$ 5 R | ValidTgts$ Creature | NumAtt$ +X | SpellDescription$ Pump.
SVar:X:Count$Valid Artifact.YouCtrl
Oracle:Make one.\n{5}{R}: Pump."""
        rows, cases = compile_scripts(script)
        case = cases[rows["Subject"]["complete"]]
        self.assertEqual(len(case["samples"]),6)
        for s in case["samples"]:
            first, second = s["steps"]
            self.assertEqual(first["created"],second["created"])
            x = s["fixture"]["players"][0]["battlefield"].count("Bone Saw")+1
            self.assertEqual(second["pieces"][second["target"]]["pt"],[10+x,10])
        proof = lab.snapshot(case)
        self.assertEqual(lab.reviewed(script,proof),["components:"+case["id"]])
        proof["samples"][0]["steps"][1]["pieces"]["mine"]["pt"][0] -= 1
        with self.assertRaises(ValueError):
            lab.reviewed(script,proof)
        for extra in ("SVar:Hidden:DB$ Draw | NumCards$ 1", "K:Ward:2", "A:AB$ Unknown | Cost$ 0"):
            rows,_ = compile_scripts(script.replace("Oracle:",extra+"\nOracle:"))
            self.assertFalse(rows["Subject"]["complete"],extra)

    def test_pair_uses_real_slots_in_both_orders_and_stays_partial(self):
        script = """Name:Subject
ManaCost:1
Types:Creature Elf
PT:1/1
A:AB$ Draw | Cost$ Sac<1/Creature> | NumCards$ 1
A:AB$ Pump | Cost$ G | Defined$ Self | NumAtt$ +1 | SpellDescription$ Test
A:AB$ Pump | Cost$ R | Defined$ Self | NumDef$ +1 | SpellDescription$ Test
Oracle:Test"""
        rows,cases = compile_scripts(script)
        self.assertFalse(rows["Subject"]["complete"])
        pairs = [cases[k] for k in rows["Subject"]["real"] if cases[k]["plan"].get("pair")]
        self.assertEqual([[x["actionIndex"] for x in c["plan"]["program"]] for c in pairs],
                         [[1,2],[2,1]])
        for c in pairs:
            a,b = c["samples"][0]["steps"]
            self.assertFalse(a["expiry"])
            self.assertTrue(b["expiry"])
            self.assertEqual(b["pieces"]["source"]["pt"],[2,2])
            self.assertEqual(b["pieces"]["source"]["end"],[1,1])
            with self.assertRaises(ValueError):
                lab.snapshot(c)

    def test_discount_requires_right_player_and_strict_condition(self):
        script = r"""Name:Test
ManaCost:2 U
Types:Sorcery
S:Mode$ ReduceCost | ValidCard$ Card.Self | Type$ Spell | Amount$ 1 | EffectZone$ All | IsPresent$ Creature.YouCtrl+withFlying | Description$ Costs {1} less.
A:SP$ Draw | NumCards$ 2 | SpellDescription$ Draw two.
Oracle:Costs {1} less.\nDraw two."""
        rows,cases = compile_scripts(script)
        off,on = cases[rows["Test"]["complete"]]["samples"]
        for active,s in enumerate((off,on)):
            self.assertEqual(s["steps"][0]["reduced"],bool(active))
            self.assertTrue(s["steps"][0]["checkMinimum"])
            players=s["fixture"]["players"]
            self.assertIn("Storm Crow",players[1-active]["battlefield"])
            self.assertEqual(players[0]["battlefield"].count("Plains"),2-active)
        for change in ("Creature.OppCtrl+withFlying","Creature.YouCtrl+withFlying | Condition$ Unknown"):
            rows,_=compile_scripts(script.replace("Creature.YouCtrl+withFlying",change))
            self.assertFalse(rows["Test"]["complete"])

    def test_cache_retry_and_missing_result(self):
        rows,cases = compile_scripts(CHAIN)
        ident = rows["Test"]["complete"]
        with tempfile.TemporaryDirectory() as tmp, patch.object(lab.subprocess,"run") as run:
            def check():
                return lab.execute("unused", Path(tmp), {ident:cases[ident]}, "version")
            for done, error in [(0,"timeout"), (3,None)]:
                out = json.dumps(dict(id=ident,done=done,error=error)).encode()
                run.return_value = SimpleNamespace(stdout=out)
                self.assertEqual(check()[ident]["error"],error)
            self.assertIsNone(check()[ident]["error"])
            self.assertEqual(run.call_count,2)
            run.return_value = SimpleNamespace(stdout=b"")
            with self.assertRaises(ValueError):
                lab.execute("unused",Path(tmp),{ident:cases[ident]},"changed")
