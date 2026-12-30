"""Guard the player-action boundary independently of native binaries and Unity."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import play_choices as pc


class DecisionReplay(unittest.TestCase):
    def setUp(self):
        self.case = dict(seq=23, key="SET/1", name="Sample")
        card = dict(id=12, printingKey=self.case["key"])
        cast = dict(seat=1, requestId=2300, kind="InputPassPriority", options=[dict(id="card:12")])
        pick = dict(seat=1, requestId=2301, kind="dialog", options=[dict(id="a"), dict(id="b")],
                    sourceCard=card.copy(), sourceCardId=12)
        self.steps = [
            dict(operation="cast", key="SET/1", index=0, view=dict(players=[dict(hand=[card])], request=cast)),
            dict(operation="option", key="SET/1", index=1, option="b", view=dict(request=pick))
        ]
        self.result = dict(steps=self.steps, assisted=[], human=dict(stage="entry"), ai=dict(stage="entry"))
        self.trace = dict(seq=23, name="Sample", result=self.result)

    def project(self):
        return pc.project([self.case], [self.trace], complete=True)

    def test_player_actions_required(self):
        self.result["assisted"] = ["Search"]
        with self.assertRaises(ValueError):
            self.project()
        del self.result["assisted"]
        with self.assertRaises(ValueError):
            self.project()

    def test_only_known_dungeon_can_replace_source(self):
        req = self.steps[1]["view"]["request"]
        req["sourceCard"] = dict(name="地底城域", zone="Command", ownerSeat=1, id=12)
        self.assertEqual(len(self.project()), 2)
        for change in [dict(id=13), dict(ownerSeat=2), dict(name="凡戴尔的失落矿坑"), dict(zone="Hand")]:
            old = req["sourceCard"]
            req["sourceCard"] = {**old, **change}
            with self.assertRaises(ValueError):
                self.project()
            req["sourceCard"] = old

    def test_dungeon_art_and_name_must_match(self):
        req = self.steps[1]["view"]["request"]
        marker = dict(name="Undercity", zone="Command", ownerSeat=1, id=12,
                      markerKind="dungeon", effectMarker=True, printingKey="TCLB/20")
        req["sourceCard"] = marker
        self.assertEqual(len(self.project()), 2)
        for change in [dict(printingKey="TAFR/21"), dict(effectMarker=False),
                       dict(name="地底城域"), dict(markerKind="emblem"), dict(name="Lost Mine of Phandelver")]:
            req["sourceCard"] = {**marker, **change}
            with self.assertRaises(ValueError):
                self.project()

    def test_option_identity(self):
        req = self.steps[1]["view"]["request"]
        for change in [dict(kind="OrderCards"), dict(seat=2), dict(requestId=2300),
                       dict(options=[dict(id="b"), dict(id="b")]),
                       dict(options=[dict(id="a"), dict(id="b", disabled=True)]),
                       dict(options=[dict(id="b"), dict(id="a")])]:
            self.steps[1]["view"]["request"] = {**req, **change}
            with self.assertRaises(ValueError):
                self.project()

    def test_miss_must_have_separate_requests(self):
        self.case["miss"] = True
        with self.assertRaises(ValueError):
            self.project()
        for step in self.steps:
            step["view"]["request"]["requestId"] += 50000
        self.assertEqual([f["seq"] for f in self.project()], [52300, 52301])

    def test_callbacks_match_one_to_one(self):
        frames = self.project()
        replies = [dict(seq=f["seq"], name="Sample", index=i, key="SET/1", calls=1, error="")
                   for i, f in enumerate(frames)]
        self.assertEqual(pc.receipts(frames, replies), {"Sample": [0, 1]})
        for change in [dict(calls=0), dict(calls=2), dict(name="Other"), dict(key="SET/2"),
                       dict(index=0), dict(index=True), dict(error="miss")]:
            bad = copy.deepcopy(replies)
            bad[1].update(change)
            with self.assertRaises(ValueError):
                pc.receipts(frames, bad)
        for bad in [replies[::-1], replies[:-1], replies * 2]:
            with self.assertRaises(ValueError):
                pc.receipts(frames, bad)
