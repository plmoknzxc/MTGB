"""Room-scoped virtual ante. Check printed copies, hand privacy and final ownership."""
from contextlib import contextmanager
from collections import Counter
from pathlib import Path
import json
import subprocess
import tempfile
from commander_smoke import Match, PLAINS, ISLAND, MOUNTAIN, key
from printing_smoke import deck
from smoke import WORKER


def ordered(cards):
    return dict(deck(dict(Counter(cards))), mainOrder=cards)


@contextmanager
def ante_game(a, b, enabled=True, ai=()):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory)/"game.json"
        path.write_text(json.dumps(dict(session="command", seed=824, formatId="none", firstPlayerSeat=1,
                            startingLife=20, aiSeats=ai, decks=[ordered(a), ordered(b)],
                            useAnte=enabled, noShuffle=True)),encoding="utf8")
        with subprocess.Popen([WORKER, path], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True, encoding="utf8", cwd=directory) as proc:
            try:
                yield Match(proc,2)
            finally:
                if proc.poll() is None:
                    proc.stdin.write('{"type":"shutdown","session":"command"}\n')
                    proc.stdin.flush()
                    proc.wait(timeout=8)


def opening(enabled, loser, ai=()):
    players = [[ISLAND]+[PLAINS]*13, [MOUNTAIN]+[ISLAND]*13]
    with ante_game(*players, enabled, ai) as t:
        def check():
            for view in t.views:
                assert view["anteEnabled"] == enabled
                for i, p in enumerate(view["players"]):
                    assert not any(c.get("markerKind") == "ante" for c in p["commandCards"])
                    assert len(p["anteCards"]) == int(enabled)
                    if enabled:
                        card, = p["anteCards"]
                        assert card["zone"] == "Ante" and card["printingKey"] == players[i][0]
                        assert card["ownerSeat"] == i+1
        check()
        assert t.player(1)["libraryCount"] == 7-int(enabled)
        t.choose("again")
        check()
        t.send(dict(type="concede",seat=loser))
        assert t.frame["winnerSeat"] == 3-loser
        changes = t.frame["matchOwnership"]
        assert len(changes) == int(enabled)
        if enabled:
            change, = changes
            assert change["fromOwnerSeat"] == loser and change["toOwnerSeat"] == 3-loser
            assert change["fromSection"] == "Main" and not change["fromSideboard"]
            assert change["printingKey"] == players[loser-1][0] and change["cardId"] > 0


def darkpact():
    swamp = "10E/372"
    with ante_game([PLAINS, "2ED/100"] + [swamp]*14, [MOUNTAIN] + [ISLAND]*15) as t:
        for turn in (1, 3, 5):
            t.main(turn, 1)
            t.play(swamp)
        t.play("2ED/100")
        assert t.request["kind"] == "InputSelectTargets"
        assert {o["card"]["printingKey"] for o in t.request["options"]
                if o.get("card",{}).get("zone") == "Ante"} == {PLAINS, MOUNTAIN}
        t.choose(key(t.player(2)["anteCards"][0]))
        t.advance(lambda:t.view["turn"] == 5 and t.view["phase"] == "MAIN2")
        assert [c["printingKey"] for c in t.player(1)["anteCards"]] == [PLAINS, swamp]
        assert not t.player(2)["anteCards"]
        t.send(dict(type="concede",seat=1))
        changes = t.frame["matchOwnership"]
        assert len({c["cardId"] for c in changes}) == len(changes) == 3
        assert {(c["fromOwnerSeat"], c["toOwnerSeat"], c["printingKey"]) for c in changes} == {
            (1, 2, PLAINS), (1, 2, swamp), (2, 1, MOUNTAIN)}


if __name__ == "__main__":
    darkpact()
    opening(False, 2)
    opening(True, 2)
    opening(True, 1)
    opening(True, 1, (2,))
    print("PASS match-only ante, privacy, mulligan and both winners")
