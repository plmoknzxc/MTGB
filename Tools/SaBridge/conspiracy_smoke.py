"""Drive the packaged SA worker through real games with draft and commander registrations."""
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import tempfile

from land_smoke import KEYS, WORKER, Table, deck


@contextmanager
def game(fmt, decks, *, seed=819, saved=False):
    with tempfile.TemporaryDirectory() as tmp:
        config = Path(tmp) / "start.json"
        config.write_text(json.dumps(dict(session="mana", formatId=fmt, seed=seed, noShuffle=saved,
            startingLife=40 if fmt == "commander" else 20, firstPlayerSeat=1,
            aiSeat=0, aiSeats=[], decks=decks)), encoding="utf-8")
        with subprocess.Popen([WORKER, config], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              encoding="utf8", cwd=tmp) as proc:
            try:
                yield proc
            finally:
                proc.stdin.close()
                assert proc.wait(timeout=5) == 0


def commanders():
    for name in ("Clara Oswald", "Faceless One", "The Prismatic Piper"):
        for mark in "WUBRG":
            d = deck({KEYS["Command Tower"]: 99})
            d["commanders"] = deck({KEYS[name]: 1})["cards"]
            d["commanderColors"] = mark
            with game("commander", [d]*4) as proc:
                for _ in range(80):
                    frame = json.loads(proc.stdout.readline())
                    req = frame["request"]
                    assert req["kind"] in ("InputMulligan", "InputPassPriority"), req["kind"]
                    view = frame["views"][0]
                    pick = "keep" if req["kind"] == "InputMulligan" else "ok"
                    if view["phase"] == "MAIN1" and req["seat"] == 1:
                        player = view["players"][0]
                        if any(player["manaPool"]):
                            assert player["manaPool"] == [int(x == mark) for x in "WUBRGC"]
                            break
                        card = (player["battlefield"] or player["hand"])[0]
                        pick = "card:" + str(card["id"])
                    proc.stdin.write(json.dumps(dict(type="respond", session="mana",
                        requestId=req["requestId"], seat=req["seat"], option=pick)) + "\n")
                    proc.stdin.flush()
                else:
                    raise AssertionError(name)


@contextmanager
def draft(cards, notes, exile=()):
    own = deck({KEYS[k]: v for k, v in cards.items()})
    own["draftSetup"] = dict(seat=3, notes=notes, chimera=[KEYS[n] for n in exile])
    own["sideboard"] = deck({KEYS[k]: exile.count(k) for k in set(exile)})["cards"]
    with game("draft", [own, deck({KEYS["Island"]: 40})]) as proc:
        t = Table(proc, 1)
        t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN1")
        yield t


def cast(t, land, name, cost):
    for i in range(cost):
        t.use("hand", land)
        if i + 1 < cost:
            t.choose("ok")
            t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN1" and any(
                x["name"] == land and "card:"+str(x["id"]) in t.options for x in t.own["hand"]))
    t.use("hand", name)
    t.forward(lambda: any(c["name"] == name for c in t.own["battlefield"]) and t.seat == 1)
    return next(c for c in t.own["battlefield"] if c["name"] == name)


def abilities():
    city = "Paliano, the High City"
    with draft({city: 40}, [dict(name=city, colors=list("WBR"))]) as t:
        t.use("hand", city)
        t.use("battlefield", city)
        assert {v.split(" · ")[0] for k, v in t.options.items() if k != "cancel"} == {"{W}", "{B}", "{R}"}
        t.choose(next(k for k, v in t.options.items() if v.startswith("{R}")))
        assert t.own["manaPool"] == [0, 0, 0, 1, 0, 0]
    for name, land in (("Lurking Automaton", "Island"), ("Pyretic Hunter", "Mountain")):
        with draft({land: 24, name: 16}, [dict(name=name, numbers=[3, 7, 1])]) as t:
            body = cast(t, land, name, 5)
            assert body["power"] == body["toughness"] == 7
    name = "Animus of Predation"
    with draft({"Forest": 24, name: 16}, [dict(name=name, removed=["10E/39", "10E/364"])]) as t:
        assert set(cast(t, "Forest", name, 5)["grantedKeywords"]) == {"FLYING", "VIGILANCE"}
    name = "Volatile Chimera"
    with draft({"Mountain": 24, name: 16}, [], ["Walking Corpse"] * 3) as t:
        assert t.own["exileCount"] == 3 and not t.own["sideboardCards"]
        cast(t, "Mountain", name, 3)
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN1" and not t.own["battlefield"][0]["tapped"])
        t.use("battlefield", name)
        t.choose("choice:0")
        t.forward(lambda: any(c["name"] == "Walking Corpse" and c["power"] == 2 for c in t.own["battlefield"]))


if __name__ == "__main__":
    commanders()
    abilities()
    print("PASS: 15 commander color games and five registered draft effects")
