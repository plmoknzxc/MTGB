import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from replay_limited import Driver


class ReplayTests(unittest.TestCase):
    def test_simultaneous_lethal_requires_both_projections(self):
        from smoke import validate_winner
        def frame(a, b):
            return dict(winnerSeat=0, views=[dict(players=[
                dict(seat=i, life=n, eliminated=True) for i,n in enumerate(pair,1)
            ]) for pair in (a,b)])
        validate_winner(frame((0,0), (0,0)), True)
        validate_winner(frame((-1,0), (-1,0)), True)
        with self.assertRaises(AssertionError):
            validate_winner(frame((0,0), (0,0)), False)
        survivor = frame((0,0), (0,0))
        survivor["views"][0]["players"][0]["eliminated"] = False
        with self.assertRaises(AssertionError):
            validate_winner(survivor, True)
        for a,b in [((0,1),(0,1)), ((-1,0),(0,0)), ((0,0),(0,1)), ((0,), (0,))]:
            with self.assertRaises(AssertionError):
                validate_winner(frame(a,b), True)

    def test_combat_responses_are_opt_in_and_only_use_enabled_watched_cards(self):
        view = dict(turn=4, turnSeat=2, phase="COMBAT", stackCount=0,
                    players=[dict(hand=[dict(id=i, printingKey=f"set/{i}") for i in range(3)])])
        req = dict(kind="InputPassPriority", options=[dict(id=f"card:{i}", disabled=i==1)
                                                     for i in range(3)]+[dict(id="ok")])
        watch = ["set/1", "set/2"]
        self.assertEqual(Driver(watch).select(req,view), "ok")
        driver = Driver(watch, play_responses=True)
        self.assertEqual(driver.select(req,dict(view,stackCount=1)), "ok")
        self.assertEqual(driver.select(req,view), "card:2")
        self.assertEqual(driver.select(req,view), "ok")
        self.assertEqual(driver.select(req,dict(view,turn=5)), "card:2")

    def test_graveyard_actions_and_cast_evidence_are_separate(self):
        cards = [dict(id=i, printingKey=f"set/{i}") for i in range(3)]
        view = dict(turn=4, turnSeat=2, phase="MAIN2", stackCount=0, stackItems=[],
                    players=[dict(hand=[], graveyardCards=cards, battlefield=[])])
        req = dict(kind="InputPassPriority", options=[dict(id=f"card:{i}", disabled=i==1)
                                                     for i in range(3)]+[dict(id="ok")])
        watch = ["set/1", "set/2"]
        self.assertEqual(Driver(watch, True).select(req, view), "ok")
        driver = Driver(watch, play_graveyard=True)
        self.assertEqual(driver.choose(req, view), "card:2")
        self.assertFalse(driver.observed["graveyard_cast"])
        items = [dict(source=cards[1], kind="spell", castFrom="Hand"),
                 dict(source=cards[1], kind="ability", castFrom="Graveyard"),
                 dict(source=cards[2], kind="spell", castFrom="Graveyard")]
        self.assertEqual(driver.choose(req, dict(view, stackCount=3, stackItems=items)), "ok")
        self.assertEqual(driver.observed["graveyard_cast"], {"set/2"})

    def test_must_block_redirect_and_second_combat(self):
        driver = Driver()
        view = {"turn": 22}
        req = dict(kind="InputBlock", options=[dict(id="block:179:141"), dict(id="block:179:172")])
        for _ in range(2):
            self.assertEqual(driver.select(req, view), "block:179:141")
            active = dict(req, options=[dict(id="block:179:141", selected=True), dict(id="block:179:172"),
                                        dict(id="block-remove:179"), dict(id="ok", disabled=True)])
            self.assertEqual(driver.select(active, view), "block:179:172")
            self.assertEqual(driver.select(dict(req, options=req["options"]+[dict(id="ok")]), view), "ok")

    def test_variable_creature_can_survive(self):
        req = dict(kind="dialog", message="原初多头龙：选择 X 的值",
                   options=[dict(id=k) for k in ("choice:0", "choice:1", "choice:2", "cancel")])
        driver = Driver()
        self.assertEqual(driver.select(req, {"turn": 1}), "choice:2")
        req["options"][2]["disabled"] = True
        self.assertEqual(driver.select(req, {"turn": 1}), "choice:1")
        req["options"][1]["disabled"] = True
        self.assertEqual(driver.select(req, {"turn": 1}), "cancel")
        req["message"] = "选择形态"
        self.assertEqual(driver.select(req, {"turn": 1}), "choice:0")

    def test_watch_only_observes_public_cards(self):
        view = dict(turn=1, stackItems=[dict(source=dict(printingKey="set/1")), dict(source=None)],
                    players=[dict(battlefield=[dict(printingKey="set/2")],
                                  hand=[dict(printingKey="set/3")])])
        req = dict(kind="dialog", options=[dict(id="yes")])
        driver = Driver(["set/1", "set/2", "set/3"])
        self.assertEqual(driver.choose(req, view), Driver().choose(req, view))
        self.assertEqual(driver.observed, {"stack":{"set/1"}, "battlefield":{"set/2"}})
