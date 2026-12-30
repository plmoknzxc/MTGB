import sys
import unittest
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import play_choices as choices


class UnityDecisions(unittest.TestCase):
    def setUp(self):
        self.case = dict(seq=1, name="Example", key="T/1")
        card = dict(id=4, printingKey="T/1")
        requests = [
            ("cast", "InputPassPriority", "card:4"),
            ("mode", "dialog", "choice:0"),
            ("target", "InputSelectTargets", "player:2"),
            ("target", "InputSelectTargets", "ok"),
        ]
        steps = []
        self.responses = []
        for seq, (op, kind, key) in enumerate(requests, 100):
            request = dict(kind=kind, seat=1, requestId=seq, sourceCard=card,
                           options=[dict(id=key)])
            view = dict(request=request, players=[dict(hand=[card])])
            steps.append(dict(operation=op, key="T/1", option=key, index=0, view=view))
            self.responses.append(dict(self.case, seq=seq, index=0, error="", calls=1))
        self.trace = dict(self.case, result=dict(human=dict(stage="entry"),
                                               ai=dict(stage="entry"), steps=steps))

    def test_each_response_is_required_exactly_once(self):
        frames = choices.project([self.case], [self.trace])
        self.assertEqual(choices.receipts(frames, self.responses), {"Example": [0]*4})
        for invalid in (self.responses[:-1], self.responses[::-1], self.responses*2):
            with self.assertRaises(ValueError):
                choices.receipts(frames, invalid)
        for change in (dict(index=1), dict(calls=2), dict(key="T/2"), dict(error="occluded")):
            replies = deepcopy(self.responses)
            replies[2].update(change)
            with self.assertRaises(ValueError):
                choices.receipts(frames, replies)

    def test_rejects_wrong_choice_or_source(self):
        for change in (dict(requestId=101), dict(sourceCard=dict(printingKey="T/2")),
                       dict(options=[dict(id="player:1")]), dict(options=[dict(id="player:2", disabled=True)]),
                       dict(options=[dict(id="player:2")]*2), dict(kind="dialog")):
            trace = deepcopy(self.trace)
            trace["result"]["steps"][2]["view"]["request"].update(change)
            with self.assertRaises(ValueError):
                choices.project([self.case], [trace])

    def test_does_not_change_frozen_input(self):
        c = dict(seq=168, fixture=dict(players=[dict(library=["Island"]), {}]))
        self.assertEqual(choices.fixture(c)["fixture"]["players"][0]["library"], ["Runeclaw Bear"])
        self.assertEqual(c["fixture"]["players"][0]["library"], ["Island"])
