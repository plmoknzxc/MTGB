from pathlib import Path
import hashlib
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from mechanic_plan import split,build
from preview_profiles import select
import range_spells
import project_effect
import replay_printings

SPELL="""Name:Example
ManaCost:2 U
Types:Instant
A:SP$ ChangeZone | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 2 | Origin$ Battlefield | Destination$ Hand | SpellDescription$ Return up to two target creatures to their owners' hands.
Oracle:Return up to two target creatures to their owners' hands."""
ENTER=r"""Name:Example
ManaCost:2 GU W
Types:Creature Bird
PT:2/2
K:Flying
T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigDraw | TriggerDescription$ When this creature enters, draw a card.
SVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1
Oracle:Flying\nWhen this creature enters, draw a card."""


class PlanTests(unittest.TestCase):
    def test_preview_never_installs(self):
        from pipeline import run_batch
        with self.assertRaises(ValueError):
            run_batch(162,True,preview=True)
        with self.assertRaises(ValueError):
            run_batch(162,False,recheck=True,preview=True)

    def test_order_counts_and_conditions(self):
        self.assertEqual(split(SPELL),split(SPELL.replace("TargetMin$ 0 | TargetMax$ 2","TargetMax$ 2 | TargetMin$ 0")))
        for other in ("TargetMin$ 1","TargetMin$ 0 | Cost$ 1","TargetMin$ 0 | Optional$ True"):
            self.assertNotEqual(split(SPELL),split(SPELL.replace("TargetMin$ 0",other)))
        self.assertIsNone(split(SPELL.replace("TargetMax$ 2","TargetMax$ 2 | TargetMax$ 1")))
        self.assertEqual(split(ENTER),split(ENTER.replace("NumCards$ 1","NumCards$ 2")))
        self.assertNotEqual(split(ENTER),split(ENTER.replace("NumCards$ 1","NumCards$ X")))
        self.assertNotEqual(split(ENTER),split(ENTER.replace("K:Flying","K:Flying\nK:Flying")))

    @patch("modular.localized",return_value={"Example":"将至多两个目标生物移回其拥有者手上。"})
    def test_unsafe_near_matches(self,_):
        self.assertEqual(range_spells.profile(SPELL)["ops"],[["Range",0,2],["Bounce",0,0]])
        for opt in ("TargetMax$ 3","TargetMax$ 2 | TargetsWithDifferentControllers$ True",
                    "TargetMax$ 2 | Cost$ T","TargetMax$ 2 | SubAbility$ Draw",
                    "TargetMax$ 2 | DividedAsYouChoose$ 2","TargetMax$ 2 | TargetMin$ 0"):
            self.assertIsNone(range_spells.profile(SPELL.replace("TargetMax$ 2",opt)))
        self.assertIsNone(range_spells.profile(SPELL+" Draw a card."))

    @patch("modular.localized",return_value={"Example":r"飞行\n当此生物进场时，抓一张牌。"})
    def test_whole_script_required(self,_):
        spec=project_effect.profile(ENTER)
        self.assertEqual(spec["keys"],["Flying"])
        self.assertEqual(spec["lines"][0],"ManaCost:2 GU W")
        for extra in ("K:Flash","K:Flying","A:AB$ Draw","SVar:Unused:DB$ GainLife | LifeAmount$ 2"):
            self.assertIsNone(project_effect.profile(ENTER.replace("K:Flying","K:Flying\n"+extra)))
        self.assertIsNone(project_effect.profile(ENTER.replace("NumCards$ 1","NumCards$ 2")))
        self.assertIsNone(project_effect.profile(ENTER.replace("Flying\\n","Vigilance\\n")))

    def test_full_queue_and_preview(self):
        scripts={"Example":[SPELL],"Peer":[SPELL.replace("Example","Peer")]}
        cards=[dict(name=n,status="candidate" if n=="Example" else "active",
                    script_sha256=hashlib.sha256(v[0].encode()).hexdigest(),cases=["case"]) for n,v in scripts.items()]
        specs={n:dict(event="range_spell",kind="Modular",ops=[["Range",0,2]]) for n in scripts}
        with tempfile.TemporaryDirectory() as d:
            plan=build(cards,scripts,specs,{"Example":"sha"},Path(d))
            self.assertEqual(plan["counts"],{"compiled":1})
            self.assertEqual(plan["preview"],["Example","Peer"])
            old=dict(engine="r",cards={"Peer":"p"},checks={"Peer":specs["Peer"]})
            new=dict(engine="r",cards={"Peer":"p","Example":"sha"},checks=specs)
            self.assertEqual(select(new,plan,old),specs)
            with self.assertRaises(ValueError):
                select(new,dict(plan,preview=["Peer"]),old)
            with self.assertRaises(ValueError):
                select(dict(new,engine="x"),plan,old)
            cards[0]["script_sha256"]="bad"
            with self.assertRaises(ValueError):
                build(cards,scripts,specs,{},Path(d))

    def test_stops_on_bad_extra_print(self):
        with tempfile.TemporaryDirectory() as d:
            worker=Path(d)/"worker"
            worker.write_bytes(b"mock")
            worker.with_name("printings.tsv").write_text("header\nA/1\tExample\nB/1\tExample\nC/1\tOther\n",encoding="utf8")
            keys={"Example":"B/1","Other":"C/1"}
            trial=dict(cards={"Example":"a","Other":"b"},checks={"Example":{"event":"range_spell"},"Other":{"event":"range_spell"}})
            delta={"A/1":"Example","B/1":"Example","C/1":"Other"}
            seen=[]
            with patch.object(replay_printings,"verify_faces",side_effect=ValueError("bad id")):
                with self.assertRaisesRegex(ValueError,"bad id"):
                    replay_printings.grouped(delta,trial,worker,keys,lambda n,s:seen.append(keys[n]))
            self.assertEqual(seen,["A/1","C/1"])
            self.assertEqual(keys["Example"],"B/1")
