import sys
from pathlib import Path
import unittest
from copy import deepcopy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import run_play_batch as play


class PlayBatch(unittest.TestCase):
    def setUp(self):
        self.case = dict(seq=1,name="Test",key="T/1",fresh=True)
        self.ui = dict(self.case, calls=1, index=1, error="")
        view = dict(players=[dict(hand=[dict(id=3, printingKey="T/1")])],
                    request=dict(kind="InputPassPriority",requestId=1,options=[dict(id="ok"),dict(id="card:3")]))
        self.frame = dict(self.case,result=dict(index=1,key="T/1",view=view))
        self.run = dict(self.case,result=dict(ai=dict(stage="entry"),human=dict(stage="entry")))

    def test_click_must_bind_to_correct_hand_and_request_once(self):
        self.assertEqual(play.clicks([self.case],[self.frame],[self.ui]), ({"Test":1},{}))
        for change in (dict(index=0),dict(index=-1),dict(calls=2),dict(key="T/2"),dict(error="blocked")):
            valid,failed=play.clicks([self.case],[self.frame],[dict(self.ui,**change)])
            self.assertFalse(valid)
            self.assertIn("Test",failed)
        self.frame["result"]["view"]["request"]["options"][1]["id"]="card:23"
        self.assertFalse(play.clicks([self.case],[self.frame],[self.ui])[0])

    def test_missing_rows_or_reordered_names_fail(self):
        with self.assertRaises(ValueError):
            play.clicks([self.case],[self.frame],[])
        with self.assertRaises(ValueError):
            play.evaluate([self.case],{},[self.run],[dict(self.run,name="Other")])

    def test_failure_never_hidden_by_regression(self):
        control = dict(seq=2,name="Old",fresh=False)
        success = dict(control,result=dict(human=dict(stage="combat"),ai=dict(stage="combat")))
        for failure in (dict(error="failure"),dict(stage="different"),dict(stage="entry",life=12)):
            win=deepcopy(self.run)
            win["result"]["ai"]=failure
            result=play.evaluate([self.case,control],{},[win,success],[self.run,success])
            self.assertEqual(result["regression"]["passed"],["Old"])
            self.assertEqual(result["candidates"]["passed"],[])
            self.assertEqual(result["candidates"]["total"],1)

    def test_unverified_ability_not_eligible(self):
        base="Name:Demo\nTypes:Creature Elf\nManaCost:2 G\nPT:1/2\nK:Flying\n"
        self.assertTrue(play.eligible(base,False))
        self.assertFalse(play.eligible(base,True))
        for extra in ("A:AB$ Mana","K:Ward:2","T:Mode$ Attacks","ALTERNATE","R:Event$ DamageDone"):
            self.assertFalse(play.eligible(base+extra,False))
