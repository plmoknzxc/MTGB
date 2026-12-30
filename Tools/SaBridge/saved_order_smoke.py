"""Physical copies and real draw order through the SA worker protocol."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import tempfile

from conspiracy_smoke import game
from land_smoke import Table, KEYS, WORKER, deck
from omniscience_smoke import advance


def scenario():
    # Two distinct printings of Forest. Neither grouped order nor card
    # names alone can reproduce the requested hand.
    order = [KEYS["Evolving Wilds"]] + ["10E/380", "10E/381"] * 3
    order += [KEYS["Memnite"], KEYS["Mountain"], KEYS["Island"]] * 6
    a = deck(dict(Counter(order)))
    a["mainOrder"] = [s.lower() for s in order]
    b = deck({"10E/381": 7, "10E/380": 13})
    return [a, b], order


def hand(t):
    return [c["printingKey"] for c in t.own["hand"]]


def invalid():
    for change in ("short", "excess", "unknown"):
        decks, order = scenario()
        if change == "short":
            order.pop()
        elif change == "excess":
            order[-1] = order[0]
        else:
            order[-1] = "XXX/999"
        decks[0]["mainOrder"] = order
        with tempfile.TemporaryDirectory() as tmp:
            config = Path(tmp) / "play.json"
            config.write_text(json.dumps(dict(session="mana", formatId="none", seed=819,
                startingLife=20, firstPlayerSeat=1, aiSeats=[], noShuffle=True, decks=decks)))
            result = subprocess.run([WORKER, config], input="", encoding="utf8", cwd=tmp,
                                    capture_output=True, timeout=20)
            assert "保存的牌序" in result.stdout + result.stderr and '"views"' not in result.stdout


def opening():
    decks, order = scenario()
    for seed in (19, 819):
        with game("none", decks, seed=seed, saved=True) as proc:
            t = Table(proc, 1)
            assert hand(t) == order[:7], hand(t)
            other = t.frame["views"][1]["players"][1]
            assert [c["printingKey"] for c in other["hand"]] == ["10E/381"] * 7
            advance(t)
            assert hand(t) == order[:7]
            t.use("hand", "Evolving Wilds")
            t.use("battlefield", "Evolving Wilds")
            t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
            t.choose(next(k for k, v in t.options.items() if v == "海岛"))
            t.choose("ok")
            t.forward(lambda: t.view["turn"] == 3 and t.view["phase"] == "MAIN1" and t.seat == 1)
            assert [c["name"] for c in t.own["battlefield"]] == ["Island"]
            assert hand(t) == order[1:8], hand(t)
        with game("none", decks, seed=seed) as proc:
            t = Table(proc, 1)
            assert hand(t) != order[:7]


if __name__ == "__main__":
    opening()
    invalid()
    print("PASS saved-order")
