"""Two-Headed Giant through the packaged worker. Check all four private projections."""
from pathlib import Path
import subprocess
import tempfile
import json

from land_smoke import KEYS, WORKER, deck


def team(seat):
    return (seat - 1) // 2


def game(first=1, commander=False, bots=False):
    start = 60 if commander else 30
    decks = []
    for i in range(1, 5):
        if commander:
            d = deck({KEYS["Command Tower"]: 99})
            d["commanders"] = deck({KEYS["The Prismatic Piper"]: 1})["cards"]
            d["commanderColors"] = "G"
        else:
            d = deck({KEYS["Memnite" if team(i) == team(first) else "Island"]: 60})
        decks.append(d)
    ai = [1, 2, 4] if bots else []
    with tempfile.TemporaryDirectory() as tmp:
        config = Path(tmp)/"game.json"
        config.write_text(json.dumps(dict(session="team", formatId="commander" if commander else "none",
            twoHeadedGiant=True, seed=819, firstPlayerSeat=first, startingLife=start, aiSeats=ai, decks=decks)))
        with subprocess.Popen([WORKER, config], cwd=tmp, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, encoding="utf8") as proc:
            def send(kind, **kwargs):
                proc.stdin.write(json.dumps(dict(type=kind,session="team",**kwargs))+"\n")
                proc.stdin.flush()
            cast, attacks, turns, seen = set(), set(), {}, set()
            quitter = 0
            for step in range(700):
                raw = proc.stdout.readline()
                assert raw, (step,proc.poll())
                frame = json.loads(raw)
                views = frame["views"]
                state = views[0]
                assert state.get("turn") != 1 or state.get("phase") != "DRAW"
                for seat, view in enumerate(views,1):
                    assert view["twoHeadedGiant"] and view["seat"] == seat
                    for i,p in enumerate(view["players"],1):
                        assert p["life"] == state["players"][team(i)*2]["life"]
                        if team(i)==team(seat):
                            assert p["hand"] == views[i-1]["players"][i-1]["hand"]
                        else:
                            assert not p["hand"]
                        if step == 0 and not bots:
                            assert p["life"] == start and p["handCount"] == 7
                            assert len(p["commanders"]) == int(commander)
                if frame["type"]=="ended":
                    assert set(frame["winnerSeats"]) == {i for i in range(1,5) if team(i)==team(first)}, frame.get("winnerSeats")
                    assert quitter or bots
                    send("shutdown")
                    assert proc.wait(timeout=8)==0
                    print("PASS giant", first, commander, ai, step)
                    return
                req = frame["request"]
                seat = req["seat"]
                assert seat not in ai
                turn, active = state["turn"], state["turnSeat"]
                who = views[seat-1]["players"][seat-1]
                opts = {o["id"]:o for o in req["options"] if not o.get("disabled")}
                pick = "keep" if "keep" in opts else "ok"
                if req["kind"]=="InputPassPriority":
                    seen.add(seat)
                    if state["phase"] == "MAIN1":
                        if turn not in turns:
                            turns[turn] = active
                            assert team(active) == (team(first)+turn-1)%2
                            if not bots and turn in (1,2):
                                assert all(p["handCount"]==6+turn for p in state["players"] if team(p["seat"])==team(active))
                        if not bots and not commander and turn==1 and team(seat)==team(first) and seat not in cast and not state["stackCount"]:
                            pick="card:"+str(who["hand"][0]["id"])
                            cast.add(seat)
                    if not bots and (commander and turn>=2 and len(seen)==4 or not commander and who["life"]==start-2):
                        assert commander or len(attacks)==2, attacks
                        assert len(seen)==4
                        quitter=3 if team(first)==0 else 1
                        send("concede",seat=quitter)
                        continue
                if req["kind"]=="InputAttack":
                    assert team(first)==team(seat)
                    if seat not in attacks:
                        targets={o["defenderId"] for k,o in opts.items() if k.startswith("attack:")}
                        assert targets == {i for i in range(1,5) if team(i)!=team(first)},targets
                        pick="attack-all"
                        attacks.add(seat)
                if req["kind"] == "InputSelectCardsFromList" and pick not in opts:
                    pick = next(k for k in opts if k.startswith("card:"))
                assert pick in opts, (step,turn,seat,req["kind"],list(opts)[:8])
                send("respond",seat=seat,requestId=req["requestId"],option=pick)
            raise AssertionError((turns, seen, attacks, cast, quitter))


def plane_choices(seed, expected):
    # The default shared plane deck in the Unity room, sorted by printing key.
    keys = (["DCI/" + str(i) for i in range(41, 46)] +
            sorted("HOP/OHOP" + str(i) for i in [1, 2, 3, *range(10, 38)]) +
            ["MOC/141", "MOC/151", "MOC/154", "MOC/158"])
    decks = [deck({"10E/364": 59, KEYS["Erayo, Soratami Ascendant"]: 1}) for _ in range(4)]
    decks[0]["planes"] = deck(dict.fromkeys(keys, 1))["cards"]
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "table.json"
        path.write_text(json.dumps(dict(decks=decks, session="planes", formatId="none",
            seed=seed, startingLife=30, firstPlayerSeat=1, aiSeats=[],
            twoHeadedGiant=True, planechase=True)))
        with subprocess.Popen([WORKER, path], cwd=tmp, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, encoding="utf8") as proc:
            def send(kind, **data):
                proc.stdin.write(json.dumps(dict(type=kind, session="planes", **data))+"\n")
                proc.stdin.flush()

            rolled, passed, cases = set(), set(), set()
            for _ in range(180):
                frame = json.loads(proc.stdout.readline())
                assert "request" in frame, (seed, frame.get("error"))
                req = frame["request"]
                seat = req["seat"]
                view = frame["views"][seat-1]
                options = [o["id"] for o in req["options"] if not o.get("disabled") and not o.get("selected")]
                assert options, (seed, req["kind"])
                answer = next((k for k in ("keep", "ok", "confirm-cards") if k in options), options[0])
                order = None
                if "submit-order" in options:
                    answer = "submit-order"
                    order = [int(k.split(":")[1]) for k in options if k.startswith("order:")]
                    cases.add("order")
                if req["kind"] == "InputSelectCardsFromList" and answer in ("ok","confirm-cards"):
                    cases.add("discard" if view["phase"] == "CLEANUP" else "select")
                if req["kind"] == "InputPassPriority":
                    passed.add(seat)
                    die = "card:" + str(view["planarDieId"])
                    if (view["phase"] == "MAIN1" and view["planarDieCost"] == 0 and
                            die in options and view["turn"] not in rolled):
                        rolled.add(view["turn"])
                        answer = die
                    elif len(rolled) >= 2 and len(passed) == 4:
                        send("shutdown")
                        assert proc.wait(timeout=8) == 0
                        assert expected in cases, (seed, cases)
                        print("PASS plane choices", seed, expected)
                        return
                send("respond", seat=seat, requestId=req["requestId"], option=answer, order=order)
            raise AssertionError((seed, rolled, passed, cases, req["kind"]))


if __name__ == "__main__":
    game()
    game(first=3)
    game(commander=True)
    game(bots=True)
    for seed, case in [(2, "select"), (10, "order"), (15, "discard")]:
        plane_choices(seed, case)
