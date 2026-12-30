"""Exercise end review with real terminal frames, private zones and pending choices."""
from collections import Counter
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import tempfile

from commander_smoke import Match, deck
from saved_order_smoke import scenario
from session_smoke import opening
from smoke import WORKER


@contextmanager
def table(decks, **settings):
    cfg = opening(decks, noShuffle=True, session="command", **settings)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "start.json"
        path.write_text(json.dumps(cfg), encoding="utf8")
        with subprocess.Popen([WORKER, path], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              encoding="utf8") as proc:
            try:
                yield Match(proc, len(decks))
            finally:
                if proc.poll() is None:
                    # A rejected response may be followed by another frame. Drain
                    # stdout while stopping so a full pipe cannot mask the failure.
                    try:
                        proc.communicate('{"type":"shutdown","session":"command"}\n', timeout=10)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.communicate()
                        raise


def check(t, terminal):
    assert (t.frame["type"] == "ended") == terminal
    for i, view in enumerate(t.views):
        assert view["seat"] == i + 1
        for j, player in enumerate(view["players"]):
            cards = player.get("reviewLibrary", [])
            if terminal and i == j:
                assert len(cards) == player["libraryCount"]
                assert all(c["printingKey"] and c["name"] and c["zone"] == "Library" for c in cards)
            else:
                assert not cards, (i, j, terminal)
    return [[c["printingKey"] for c in t.player(i + 1).get("reviewLibrary", [])] for i in range(t.seats)]


def run():
    decks, order = scenario()
    for conceding in (1, 2):
        with table(decks) as t:
            check(t, False)
            t.send(dict(type="concede", seat=conceding))
            assert t.frame["winnerSeat"] == 3 - conceding
            assert check(t, True)[0] == order[7:]

    # Deliberately concede from the non-prompt seat while Lightning Bolt
    # awaits a target. No implicit choice or late target input is needed.
    top = ["10E/376", "2ED/162"] + ["10E/376"] * 58
    caster = dict(deck(dict(Counter(top))), mainOrder=top)
    with table([caster, deck({"10E/380": 60})]) as t:
        t.main(1, 1)
        t.play("10E/376")
        t.advance(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
        t.play("2ED/162")
        assert t.request["kind"] == "InputSelectTargets", t.request["kind"]
        check(t, False)
        t.send(dict(type="concede", seat=2))
        assert t.frame["winnerSeat"] == 1
        assert check(t, True)[0] == top[7:]

    # A 4-seat FFA can continue after a single player leaves the game.
    with table([deck({"10E/380": 60})] * 4, formatId="commander", startingLife=40,
               options=dict(skipDeckCheck=True)) as t:
        for i in (4, 3, 2):
            check(t, False)
            t.send(dict(type="concede", seat=i))
        check(t, True)
        assert t.frame["winnerSeat"] == 1
    with table([deck({"10E/380": 500})] * 2) as t:
        check(t, False)
        t.send(dict(type="concede", seat=2))
        assert [len(x) for x in check(t, True)] == [493, 493]
    print("PASS seats, saved order, concession during targeting, four-seat elimination and 500-card decks")


if __name__ == "__main__":
    run()
