"""Use registered sideboard printings through the real multiplayer wire protocol."""
import json
import subprocess
import tempfile
from pathlib import Path

from conspiracy_smoke import deck, game, WORKER


def registered(number, size=60, extra=None, leader=None, land="10E/364"):
    extra = extra or {}
    d = deck({land: size - sum(extra.values()), **extra})
    if leader:
        d["commanders"] = deck({leader: 1})["cards"]
    d["sideboard"] = deck({f"IKO/{number}": 1})["cards"]
    d["companion"] = d["sideboard"][0]
    return d


def reject(fmt, d):
    seats = 4 if fmt == "commander" else 2
    with tempfile.TemporaryDirectory() as tmp:
        config = Path(tmp) / "start.json"
        config.write_text(json.dumps(dict(session="mana", formatId=fmt, seed=819,
            startingLife=40 if seats == 4 else 20, firstPlayerSeat=1,
            aiSeat=0, aiSeats=[], decks=[d]*seats)), encoding="utf8")
        result = subprocess.run([WORKER, config], input="", cwd=tmp, capture_output=True,
                                encoding="utf8", timeout=20)
        assert result.returncode == 1 and not result.stdout and "行侣" in result.stderr, (
            fmt, d, result.returncode, result.stderr[:200], result.stdout[:100])


def reveal(fmt, decks):
    with game(fmt, decks) as p:
        f = json.loads(p.stdout.readline())
        assert len(f["views"]) == len(decks)
        for v in f["views"]:
            for d, actor in zip(decks, v["players"], strict=True):
                designated = d.get("companion")
                keys = [c["printingKey"] for c in actor["commandCards"] if c["printingKey"].startswith("IKO/")]
                assert keys == (["IKO/" + designated["collectorNumber"]] if designated else []), (d, keys)


def transfer(fmt):
    seats = 4 if fmt == "commander" else 2
    d = registered(222, 99, leader="V14/4", land="10E/380")
    with game(fmt, [d]*seats) as p:
        moved = False
        for _ in range(350):
            f = json.loads(p.stdout.readline())
            r = f["request"]
            seat = r["seat"]
            view = f["views"][0]
            player = view["players"][0]
            for i, v in enumerate(f["views"]):
                actor = v["players"][0]
                assert [c["printingKey"] for c in actor["commanders"]] == ["V14/4"]
                assert actor["commanderCastCounts"] == [0]
                assert [c["printingKey"] for c in actor["commandCards"]] == ([] if moved else ["IKO/222"])
                if i:
                    assert not actor.get("hand")
                for other in v["players"][1:]:
                    assert [c["printingKey"] for c in other["commandCards"]] == ["IKO/222"]
            if moved:
                assert not view["stackCount"] and any(c["printingKey"] == "IKO/222" for c in player["hand"])
                assert sum(c["tapped"] for c in player["battlefield"]) == 3
                return
            options = {o["id"] for o in r["options"]}
            pick = "keep" if "keep" in options else "ok"
            if r["kind"] == "InputSelectCardsFromList" and "ok" not in options:
                pick = next(o["id"] for o in r["options"] if not o.get("selected"))
            if seat == 1 and r["kind"] == "InputPassPriority":
                action = "card:" + str(player["commandCards"][0]["id"])
                if action in options:
                    assert view["phase"] == "MAIN1" and len(player["battlefield"]) == 3
                    pick, moved = action, True
                elif view["phase"] == "MAIN1":
                    pick = next(("card:" + str(c["id"]) for c in player["hand"]
                                 if "card:" + str(c["id"]) in options), "ok")
            assert pick in options, (pick, r)
            p.stdin.write(json.dumps(dict(type="respond", session="mana", requestId=r["requestId"],
                                          seat=seat, option=pick)) + "\n")
            p.stdin.flush()
        raise AssertionError("Companion never moved to hand")


def restrictions():
    for i in (221, 222, 224, 225, 226, 227, 228, 231, 232, 233):
        d = registered(i, 80)
        other = dict(d)
        del other["companion"]
        reveal("none", [d, other])
    for i, bad in ((221, {"2ED/162": 1}), (222, {"2ED/55": 1}), (224, {"10E/268": 1}),
                   (225, {"DCI/61": 1}), (226, {"V14/4": 1}), (227, {"DCI/61": 2}),
                   (228, {"DCI/61": 1}), (231, {"10E/268": 1, "10E/31": 1}),
                   (233, {"10E/268": 1})):
        reject("none", registered(i, 80, extra=bad))
    for fmt, size in (("none", 80), ("sealed", 60), ("draft", 60)):
        reject(fmt, registered(232, size - 1))
        reveal(fmt, [registered(232, size)] * 2)


def commander_restrictions():
    # These libraries alone pass. Only the commander violates the restriction.
    for number, leader in ((222, "CON/121"), (221, "V14/4"), (226, "V14/4"), (232, "V14/4")):
        reject("commander", registered(number, 99, leader=leader))
    # An opponent's commander must not change the result for this seat.
    good = registered(222, 99, leader="V14/4")
    other = registered(221, 99, leader="CON/121")
    reveal("commander", [good, other, good, other])
    for fmt in ("duelcommander", "commander"):
        transfer(fmt)


def proclamation():
    # Different players may have different minimums even at the same table.
    d = registered(232, 55)
    d["conspiracies"] = ["CNS/1"]
    reveal("draft", [d, registered(232, 60)])
    d["cards"][0]["count"] -= 1
    reject("draft", d)


if __name__ == "__main__":
    restrictions()
    commander_restrictions()
    proclamation()
    print("PASS ten companion restrictions, formats, command zone, private payment and four seats")
