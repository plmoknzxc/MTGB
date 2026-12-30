"""Guard dispatch and independently falsify the per-printing assertions."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from table_profiles import cases
import table_protocol as protocol


class TableProtocol(unittest.TestCase):
    def test_deck_identity_and_auxiliary_choices(self):
        with patch.dict(protocol.KEYS, {name: row["key"] for name, row in cases().items()}), \
                patch.object(protocol, "game", lambda fmt, decks: (fmt, decks)):
            for name, row in cases().items():
                helper = protocol.HELP.get(name, (protocol.ROCK if name in protocol.ALLY else None, None))[0]
                for key in row["printings"]:
                    script = row["variants"].get(key, row["script"])
                    fmt, (own, foe) = protocol._start(name, key, helper, script)
                    first = own["cards"][0]
                    self.assertEqual(first["setCode"] + "/" + first["collectorNumber"], key)
                    self.assertEqual(sum(c["count"] for c in own["cards"]), 60)
                    if "OpenAttraction" in script:
                        self.assertEqual(len(set(own["attractionDeck"])), 10)
                    if "AssembleContraption" in script:
                        self.assertEqual(len(set(own["contraptionDeck"])), 15)
                    if name == "Regicide":
                        self.assertEqual(fmt, "draft")
                        self.assertIn("R", own["draftSetup"]["notes"][0]["colors"])
                        self.assertTrue(any(c["setCode"] + "/" + c["collectorNumber"] == protocol.KEYS["Raging Goblin"]
                                            for c in foe["cards"]))

    def test_each_printing_has_a_separate_game(self):
        with patch.object(protocol, "_printing") as run:
            for name, row in cases().items():
                spec = dict(lane=row["lane"], fixture=row["seq"])
                with patch.dict(protocol.KEYS, {name: row["key"]}):
                    protocol.check(name, row, spec)
        played = [(call.args[0], call.args[2]) for call in run.call_args_list]
        expected = [(name, k) for name, row in cases().items() for k in row["printings"]]
        self.assertEqual(len(played), 272)
        self.assertCountEqual(played, expected)

    def test_printing_replay_checks_only_its_own_key(self):
        import replay_printings
        import tempfile
        checks = {n: dict(kind="Entry", fixture=r["seq"], lane=r["lane"]) for n, r in cases().items()}
        enabled = {k: n for n, r in cases().items() for k in r["printings"]}
        def check(name, spec):
            protocol.check(name, cases()[name], spec)
        with tempfile.TemporaryDirectory() as tmp, patch.object(protocol, "_printing") as run, \
                patch.dict(protocol.KEYS, {n: r["key"] for n, r in cases().items()}):
            worker = Path(tmp) / "printings.tsv"
            worker.write_text("header\n" + "".join(f"{k}\t{n}\n" for k, n in enabled.items()), encoding="utf8")
            result = replay_printings.replay(enabled, checks, worker, protocol.KEYS, check)
        self.assertEqual(result["passed"], enabled)
        self.assertCountEqual([(c.args[2], c.args[0]) for c in run.call_args_list], enabled.items())
        self.assertTrue(all("replay_printing" not in s for s in checks.values()))

    def test_different_elementals_cannot_share_a_result(self):
        row = cases()["Garbage Elemental"]
        key = "UST/82d"
        a = dict(battlefield=[dict(name=row["name"], printingKey=key, toughness=3)])
        b = dict(life=18)
        view = dict(players=[a, b])
        remote = dict(players=[a, b.copy()])
        table = SimpleNamespace(frame=dict(views=[view, remote]))
        before = [{}, dict(life=20)]
        protocol._public(table, row, key, before)
        # A successful cast with no damage on one seat must fail too.
        remote["players"][1]["life"] = 20
        with self.assertRaises(AssertionError):
            protocol._public(table, row, key, before)
        remote["players"][1]["life"] = 18
        a["battlefield"][0]["toughness"] = 2
        with self.assertRaises(AssertionError):
            protocol._public(table, row, key, before)


if __name__ == "__main__":
    unittest.main()
