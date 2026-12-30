"""No admission files or worker installation needed for these boundaries."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import component_lab as lab
import validation_matrix as vm
from matrix_model import WALKER, targets

SPELL="Name:Demo\nManaCost:1 B\nTypes:Instant\n"
CREATURE="Name:Demo\nManaCost:2 U\nTypes:Creature Human\nPT:2/2\n"


def plans(text):
    return list(vm.proposals("Demo",text+"\nOracle:Fixture"))


class Matrix(unittest.TestCase):
    def test_missing_mode_does_not_hide_other_modes(self):
        script=SPELL+"""A:SP$ Charm | Choices$ Hit,Unknown,Life | CharmNum$ 2 | MinCharmNum$ 1
SVar:Hit:DB$ DealDamage | ValidTgts$ Creature | NumDmg$ 2
SVar:Unknown:DB$ Unknown
SVar:Life:DB$ GainLife | Defined$ You | LifeAmount$ 3"""
        rows=plans(script)
        self.assertEqual({k for k,_,v in rows if v},{"0 X=0","2 X=0","0,2 X=0"})
        self.assertEqual({k for k,_,v in rows if not v},{"1 X=0","0,1 X=0","1,2 X=0"})
        self.assertTrue(all(s["reject"] for _,_,v in rows if v for s,_ in [v]))

    def test_multi_target_controls(self):
        picks,bad=targets(dict(ValidTgts="Creature,Planeswalker",TargetMin="1",TargetMax="2"))
        self.assertEqual({len(p) for p in picks},{1,2})
        self.assertIn(((0,"battlefield",WALKER),),picks)
        self.assertIn((),bad)
        self.assertTrue(any(len(v)==2 and v[0]==v[1] for v in bad))
        self.assertTrue(any(len(v)==3 for v in bad))
        self.assertTrue(any(v and v[0][1]=="graveyard" for v in bad))
        with self.assertRaises(ValueError):
            targets(dict(ValidTgts="Creature,Unsupported"))

    def test_mana_not_an_activation_index(self):
        script="""Name:Demo
ManaCost:no cost
Types:Land
A:AB$ Mana | Cost$ T | Produced$ C
A:AB$ Unknown | Cost$ 2
A:AB$ Tap | Cost$ 1 T | ValidTgts$ Land
Oracle:Fixture"""
        path,=lab.contexts(lab.decode(script))
        self.assertEqual(path["actionIndex"],1)
        self.assertEqual(path["line"],6)

    def test_repeated_events_and_limit(self):
        script=CREATURE+"""T:Mode$ LifeGained | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ Grow
SVar:Grow:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1
T:Mode$ CounterAddedOnce | ValidCard$ Card.Self | CounterType$ P1P1 | TriggerZones$ Battlefield | ActivationLimit$ 1 | Execute$ Next
SVar:Next:DB$ Draw | Defined$ You | NumCards$ 1"""
        _,_,(_,result)=plans(script)[0]
        steps=result["events"]
        self.assertEqual([len(x["stack"]) for x in steps],[6,2,4])
        self.assertEqual([x["state"][0]["board"]["Demo"][4] for x in steps],[1,1,2])
        self.assertEqual([x["state"][0]["library"] for x in steps],[39,39,39])

    def test_payment_branches_are_independent(self):
        rows=plans(SPELL+"""K:AlternateAdditionalCost:Sac<1/Creature>:PayLife<3>
A:SP$ Draw | NumCards$ 2""")
        self.assertEqual({v[0]["additional"] for _,_,v in rows},{0,1})
        for _,_,(s,result) in rows:
            me=result["resolved"][0]
            self.assertEqual(me["hand"],["Island","Island"])
            if "price" in s:
                self.assertNotIn(s["price"][2],me["board"])
                self.assertIn(s["price"][2],me["graveyard"])
            else:
                self.assertEqual(me["life"],47)

    def test_read_parent_after_move(self):
        script=SPELL+"""A:SP$ ChangeZone | Origin$ Graveyard | Destination$ Hand | ValidTgts$ Creature.YouOwn | SubAbility$ Hit
SVar:Hit:DB$ DealDamage | ValidTgts$ Creature | NumDmg$ X
SVar:X:ParentTargeted$CardPower"""
        _,_,(_,out)=plans(script)[0]
        self.assertEqual(out["resolved"][0]["board"]["Runeclaw Bear"][2],1)
        self.assertIn("Fugitive Wizard",out["resolved"][0]["hand"])

    def test_static_and_temporary_have_different_lifetimes(self):
        static=SPELL.replace("Instant","Enchantment")+"S:Mode$ Continuous | Affected$ Creature.YouCtrl | AddPower$ 2"
        _,_,(_,s)=plans(static)[0]
        self.assertEqual(s["late"][0]["board"]["Memnite"][0],3)
        self.assertEqual(s["removed"][0]["board"]["Memnite"][0],1)
        _,_,(_,p)=plans(SPELL+"A:SP$ PumpAll | ValidCards$ Creature.YouCtrl | NumAtt$ +2")[0]
        self.assertEqual(p["late"][0]["board"]["Memnite"][0],1)
        self.assertEqual(p["end"][0]["board"]["Runeclaw Bear"][0],2)

    def test_bad_results_and_types_are_rejected(self):
        _,_,(_,expected)=plans(SPELL+"A:SP$ Draw | NumCards$ 2")[0]
        for path,value in [("library",40),("life",True),("hand",[])]:
            actual=deepcopy(expected)
            actual["resolved"][0][path]=value
            self.assertIn(path,vm.difference(expected,actual))
        self.assertTrue(vm.difference({"n":1},{"n":True}))

    def test_cycle_and_unhandled_fields_are_gaps(self):
        for effect in ("A:SP$ Draw | NumCards$ 1 | Unknown$ True",
                       "A:SP$ Draw | NumCards$ 1 | SubAbility$ More\nSVar:More:DB$ Draw | NumCards$ 1 | SubAbility$ More"):
            self.assertIsNone(plans(SPELL+effect)[0][2])

    def test_any_includes_both_walkers(self):
        picks,_=targets({"ValidTgts":"Any"})
        for i in (0,1):
            self.assertIn(((i,"player",""),),picks)
            self.assertIn(((i,"battlefield",WALKER),),picks)
        with self.assertRaises(ValueError):
            targets({"ValidTgts":"Any.YouCtrl"})

    def test_land_play_and_token(self):
        script=CREATURE+"""T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Land.YouCtrl | TriggerZones$ Battlefield | Execute$ Make
SVar:Make:DB$ Token | TokenScript$ w_1_1_soldier | TokenAmount$ 2"""
        _,_,(_,result)=plans(script)[0]
        seq=result["events"]
        self.assertEqual([len(e["state"][0]["tokens"]) for e in seq],[0,2,2])
        self.assertIn("Forest",seq[1]["state"][0]["board"])
        self.assertEqual(seq[1]["stack"],[1,1])

    def test_token_bonus_not_shared_with_opponent(self):
        plan={"script":CREATURE+"S:Mode$ Continuous | Affected$ Squirrel.YouCtrl | AddPower$ 1 | AddToughness$ 1"}
        samples=[dict(pieces={},created=dict(key="g_1_1_squirrel",seat=i,n=2,tapped=False),
                      fixture={"players":[{}]}) for i in (0,1)]
        vm.context_layers(plan,samples)
        self.assertEqual(samples[0]["created"]["modified"],dict(pt=[2,2],keys=[]))
        self.assertNotIn("modified",samples[1]["created"])

    def test_extra_cost_branch_preserves_other_choice(self):
        sample=dict(fixture={"players":[{"battlefield":["Swamp"]}]})
        vm.context_costs({},["K:AlternateAdditionalCost:Sac<1/Creature>:4"],sample)
        self.assertEqual(sample["chooseExtra"],1)
        self.assertTrue(sample["checkMinimum"])
        self.assertEqual(len(sample["fixture"]["players"][0]["battlefield"]),5)

    def test_unscanned_scripts_are_checked_before_selection(self):
        row=dict(status="active",name="Demo",script_sha256="stale")
        with self.assertRaises(ValueError):
            vm.verified_sources(vm.encode(row),{"Demo":CREATURE})

    def test_gap_is_not_a_pass(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            folder=Path(tmp)
            (folder/"components").mkdir()
            (folder/"components"/"需复核.csv").write_text("英文名,用例\n",encoding="utf8")
            rows=[dict(name="Demo",baseline="active",status=x,error="unknown") for x in ("pass","unmodeled")]
            report=vm.report_gaps(folder,dict(active=1,candidate=0),rows,dict(review=0),{})
            self.assertTrue(report["open"])
            self.assertEqual(report["partial_names"],1)
            self.assertEqual(report["passed_names"],1)

    def test_mill_replacement_needs_nonzero_event(self):
        plan=dict(activation=True,ops=[dict(op="Mill")],script=CREATURE+
                  "R:Event$ Mill | ActiveZones$ Battlefield | ValidPlayer$ Player.Opponent | ReplaceWith$ More\n"
                  "SVar:More:DB$ ReplaceEffect | VarName$ Number | VarValue$ Y\nSVar:Y:ReplaceCount$Number/Plus.4")
        for n,want in ((0,0),(1,5),(3,7)):
            sample=dict(fixture={"players":[{"battlefield":[]}]},pieces={},target="none",
                        players=[[50,0,48,0,0],[50,0,48-n,n,0]])
            vm.context_layers(plan,[sample])
            self.assertEqual(sample["players"][1][2:4],[48-want,want])

    def test_optional_trigger_keeps_both_answers(self):
        plan=dict(activation=True,ops=[dict(op="DealDamage")],script=CREATURE+
                  "T:Mode$ DamageDone | ValidSource$ Card.Self | ValidTarget$ Player | TriggerZones$ Battlefield | OptionalDecider$ You | Execute$ Draw\n"
                  "SVar:Draw:DB$ Draw | Defined$ You | NumCards$ 1")
        samples=[dict(fixture={"players":[{"battlefield":[]}]},pieces={},target="B",
                      players=[[50,0,48,0,0],[49,0,48,0,0]])]
        vm.context_layers(plan,samples)
        self.assertEqual([(s["optional"],s["players"][0][1]) for s in samples],[(True,1),(False,0)])

    def test_conditional_copy_requires_condition(self):
        plan=dict(activation=False,ops=[dict(op="Pump")],script=SPELL+
                  "T:Mode$ SpellCast | ValidCard$ Card.Self | TriggerZones$ Stack | CheckSVar$ X | SVarCompare$ GE1 | Execute$ Copy\n"
                  "SVar:Copy:DB$ CopySpellAbility | Defined$ TriggeredSpellAbility\nSVar:X:Count$LifeYouGainedThisTurn")
        sample=dict(fixture={"players":[{"battlefield":[]}]},pieces={},target="mine",players=[[],[]])
        vm.context_layers(plan,[sample])
        self.assertNotIn("depth",sample)
