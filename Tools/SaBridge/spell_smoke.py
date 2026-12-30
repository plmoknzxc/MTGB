"""Drive two independent seats over the real authority protocol, without Forge."""
import json
from pathlib import Path
import subprocess
import tempfile

from printing_smoke import deck
from smoke import WORKER


def test(mode, first, seed, fmt="none", life=20):
    red = deck({"10E/376": 27, "2ED/162": 33})
    other = deck({"10E/368": 27, "2ED/55": 33} if mode == "counter" else
                 {"10E/380": 27, "10E/268": 33})
    decks = [red, other] if first == 1 else [other, red]
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "start.json"
        path.write_text(json.dumps(dict(session="test", seed=seed, formatId=fmt, startingLife=life,
            firstPlayerSeat=first, aiSeat=0, aiSeats=[], decks=decks)))
        proc = subprocess.Popen([WORKER, path], cwd=temp, stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, encoding="utf-8")
        def send(**fields):
            proc.stdin.write(json.dumps(dict(session="test", **fields)) + "\n")
            proc.stdin.flush()

        def read():
            raw = proc.stdout.readline()
            assert raw, proc.poll()
            return json.loads(raw)

        acting = 0
        cancelled = resolved = seen = False
        stale = None
        target = None
        casting = {}
        try:
            for step in range(500):
                f = read()
                if f["type"] == "ended":
                    assert mode == "face" and life <= 3 and seen and f["winnerSeat"] == first
                    assert all(v["formatId"] == fmt and v["players"][2-first]["life"] <= 0
                               for v in f["views"])
                    send(type="shutdown")
                    assert proc.wait(timeout=4) == 0
                    resolved = True
                    break
                r = f["request"]
                seat = r["seat"]
                v = f["views"][seat-1]
                assert seat == r["playerSeat"] == v["seat"]
                for i, vs in enumerate(f["views"]):
                    assert vs["formatId"] == fmt
                    if not step:
                        assert all(p["life"] == life for p in vs["players"])
                    assert not vs["players"][1-i]["hand"]
                    assert vs["players"][i]["handCount"] == len(vs["players"][i]["hand"])
                    if vs["seat"] != seat:
                        assert not vs["canRespond"]
                def reply(key, who=seat, rid=r["requestId"]):
                    send(type="respond", option=key, seat=who, requestId=rid)
                def reject(key, who=seat, rid=r["requestId"]):
                    reply(key, who, rid)
                    assert read()["type"] == "rejected" and read() == f
                if not step:
                    reject("keep", 3-seat)
                choices = {o["id"]: o for o in r["options"]}
                own = v["players"][seat-1]
                red_side = v["players"][first-1]
                opponent = v["players"][2-first]
                stack = v["stackItems"]
                kind = r["kind"]
                key = "ok"
                if stack:
                    entry = stack[0]
                    if entry["id"] not in casting and entry["source"]["name"] in ("Lightning Bolt", "Counterspell"):
                        assert entry["source"]["id"] == preview
                        casting[entry["id"]] = preview
                    if entry["id"] in casting:
                        assert entry["source"]["id"] == casting[entry["id"]]
                if kind == "InputMulligan":
                    key = "keep"
                elif kind == "InputSelectTargets":
                    preview = r["sourceCardId"]
                    assert r["minCount"] == r["maxCount"] == r["remainingCount"] == 1
                    assert r["sourceCard"] in own["hand"] and r["sourceCard"]["id"] == r["sourceCardId"]
                    assert "cancel" in choices and "ok" not in choices
                    reject("card:999999")
                    if not cancelled:
                        stale = r["requestId"]
                        snapshot = own
                        key = "cancel"
                        cancelled = True
                    elif seat == first:
                        if stale:
                            assert own == snapshot
                            reject("player:"+str(3-seat), rid=stale)
                            stale = None
                        if mode == "double":
                            key = f"card:{target}"
                            assert choices[key]["card"]["id"] == target
                        else:
                            key = f"player:{3-seat}"
                    else:
                        assert mode == "counter" and len(stack) == 1
                        key = f"stack:{stack[0]['id']}"
                        assert not any(k.startswith(("player:", "card:")) for k in choices)
                elif kind == "InputPassPriority":
                    hand = {f"card:{c['id']}": c for c in own["hand"] if f"card:{c['id']}" in choices}
                    land = next((k for k,c in hand.items() if c["land"]), None)
                    spell = next((k for k,c in hand.items() if not c["land"]), None)
                    creatures = [c for c in opponent["battlefield"] if c["creature"]]
                    if stack and stack[0]["source"]["name"] == "Lightning Bolt":
                        t, = stack[0]["targets"]
                        assert f["views"][0]["stackItems"] == f["views"][1]["stackItems"]
                        assert t["id"] == (target if mode == "double" else 3-first)
                        if mode == "double":
                            assert t["kind"] == "card"
                            if not creatures:
                                assert t["leftZone"] and "card" not in t
                                seen = True
                            else:
                                assert t["zone"] == "Battlefield" and t["card"]["id"] == target
                        else:
                            assert t["kind"] == "player" and t["playerSeat"] == 3-first
                            if mode == "face":
                                seen = True
                    if len(stack) == 2 and mode == "counter":
                        t, = stack[0]["targets"]
                        assert t["kind"] == "stack" and t["stackId"] == stack[1]["id"]
                        seen = True
                    if not stack and seen:
                        assert opponent["life"] == life - (3 if mode == "face" else 0)
                        assert red_side["graveyard"].count("Lightning Bolt") == (2 if mode == "double" else 1)
                        if mode == "counter": assert "Counterspell" in opponent["graveyard"]
                        if mode == "double": assert "Grizzly Bears" in opponent["graveyard"]
                        send(type="concede",seat=3-seat)
                        end = read()
                        assert end["type"] == "ended" and end["winnerSeat"] == seat
                        assert all(v["formatId"] == fmt for v in end["views"])
                        send(type="shutdown")
                        assert proc.wait(timeout=4) == 0
                        resolved = True
                        break
                    if land:
                        key = land
                    elif spell and seat == first and v["turnSeat"] == first and v["phase"] == "MAIN1":
                        if not stack and (mode == "face" or mode == "counter" and len(opponent["battlefield"]) >= 2):
                            key = spell
                        if mode == "double" and creatures and len(stack) < 2 and len(red_side["battlefield"]) >= 2:
                            target = creatures[0]["id"]
                            key = spell
                    elif spell and seat != first and (mode == "counter" and len(stack)==1 or mode == "double" and not creatures and not target):
                        key = spell
                elif kind == "InputSelectCardsFromList":
                    if key not in choices:
                        key = next(k for k,o in choices.items() if k.startswith("card:") and not o.get("selected"))
                assert key in choices, (kind, key, choices.keys())
                reply(key)
                acting |= seat
            assert resolved and acting == 3 and cancelled and stale is None, (mode, first, seed)
            print("PASS", fmt, life, mode, "first", first, "turn", v["turn"])
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


def sweep(first, counter):
    from land_smoke import table
    with table({"Plains": 34, "Elite Vanguard": 12, "Day of Judgment": 14}, first,
               opponent={"Tundra": 32, "Savannah Lions": 14, "Counterspell": 14}) as t:
        cast = answered = False
        for _ in range(500):
            active = t.frame["views"][t.seat-1]
            player = active["players"][t.seat-1]
            def playable(name):
                return next(("card:"+str(c["id"]) for c in player["hand"]
                             if c["name"] == name and "card:"+str(c["id"]) in t.options), None)
            key = "ok"
            stack = active["stackItems"]
            if t.request["kind"] == "InputSelectTargets":
                assert counter and cast and t.seat != first and len(stack) == 1
                key = "stack:" + str(stack[0]["id"])
                answered = True
            elif t.request["kind"] == "InputPassPriority":
                if cast and not stack:
                    assert answered == counter
                    for v in t.frame["views"]:
                        for p in v["players"]:
                            creature = "Elite Vanguard" if p["seat"] == first else "Savannah Lions"
                            assert sum(c["name"] == creature for c in p["battlefield"]) == int(counter)
                            assert p["graveyard"].count(creature) == int(not counter)
                            assert any(c["land"] for c in p["battlefield"])
                    assert "Day of Judgment" in t.own["graveyard"]
                    assert ("Counterspell" in t.opp["graveyard"]) == counter
                    print("PASS Day of Judgment", first, "countered" if counter else "resolved")
                    return
                if cast:
                    assert stack[-1]["source"]["name"] == "Day of Judgment" and not stack[-1]["targets"]
                    if counter and t.seat != first and not answered:
                        key = playable("Counterspell")
                elif not stack and active["turnSeat"] == t.seat and active["phase"] == "MAIN1":
                    creature = "Elite Vanguard" if t.seat == first else "Savannah Lions"
                    key = playable("Plains" if t.seat == first else "Tundra")
                    if not key and not any(c["creature"] for c in player["battlefield"]):
                        key = playable(creature)
                    if not key and t.seat == first and all(any(c["creature"] for c in p["battlefield"])
                                                           for p in active["players"]):
                        key = playable("Day of Judgment")
                        cast = bool(key)
                    key = key or "ok"
            elif t.request["kind"] == "InputSelectCardsFromList" and key not in t.options:
                key = next(o["id"] for o in t.request["options"] if not o.get("selected"))
            t.choose(key)
        raise AssertionError("sweeper did not resolve")


def flying_sweep(first):
    from counter_smoke import main
    from land_smoke import table
    from pump_smoke import resolve
    with table({"Forest": 29, "Ornithopter": 3, "Memnite": 17, "Whirlwind": 11}, first) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", "Forest")
            if turn == 1:
                for name in ("Ornithopter", "Memnite"):
                    t.use("hand", name)
                    resolve(t)
        t.use("hand", "Whirlwind")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["name"] == "Whirlwind" and not item["targets"]
            assert len(view["players"][first-1]["battlefield"]) == 6
        resolve(t)
        for view in t.frame["views"]:
            p = view["players"][first-1]
            assert sorted(p["graveyard"]) == ["Ornithopter", "Whirlwind"]
            assert [c["name"] for c in p["battlefield"] if c["creature"]] == ["Memnite"]


def enemy_sweep(first):
    from counter_smoke import main, cast_from_hand
    from land_smoke import table
    from pump_smoke import resolve
    spell = "End the Festivities"
    with table({"Mountain":25, "Memnite":15, spell:20}, first, opponent={"Memnite":60}) as t:
        main(t, 1)
        t.use("hand", "Mountain")
        t.use("hand", "Memnite")
        resolve(t)
        main(t, 2)
        cast_from_hand(t, "Memnite")
        main(t, 3)
        t.use("hand", spell)
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert item["source"]["name"] == spell and not item["targets"]
            assert all(p["life"] == 20 for p in v["players"])
        resolve(t)
        for v in t.frame["views"]:
            own, other = v["players"][first-1], v["players"][2-first]
            assert own["life"] == 20 and own["graveyard"] == [spell]
            assert [c["name"] for c in own["battlefield"] if c["creature"]] == ["Memnite"]
            assert other["life"] == 19 and other["graveyard"] == ["Memnite"] and not other["battlefield"]


def changeling(first):
    from counter_smoke import main
    from land_smoke import table
    from pump_smoke import resolve
    survivor, spell = "Universal Automaton", "Fiery Cannonade"
    with table({"Mountain": 29, survivor: 3, "Memnite": 17, spell: 11}, first) as t:
        for turn in (1, 3, 5):
            main(t, turn)
            t.use("hand", "Mountain")
            if turn == 1:
                for name in (survivor, "Memnite"):
                    t.use("hand", name)
                    resolve(t)
        t.use("hand", spell)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["name"] == spell and not item["targets"]
            assert len(view["players"][first-1]["battlefield"]) == 5
        resolve(t)
        for view in t.frame["views"]:
            player = view["players"][first-1]
            assert sorted(player["graveyard"]) == [spell, "Memnite"]
            card, = [c for c in player["battlefield"] if c["creature"]]
            assert card["name"] == survivor and card["damage"] == 0


def affinity(first):
    from land_smoke import table
    from pump_smoke import resolve
    with table({"Memnite": 40, "Frogmite": 20}, first) as t:
        frog = next("card:" + str(c["id"]) for c in t.own["hand"] if c["name"] == "Frogmite")
        for count in range(4):
            assert frog not in t.options
            t.use("hand", "Memnite")
            assert frog not in t.options
            resolve(t)
            assert (frog in t.options) == (count == 3)
        t.choose(frog)
        item, = t.view["stackItems"]
        assert item["source"]["name"] == "Frogmite"
        resolve(t)
        assert sorted(c["name"] for c in t.own["battlefield"]) == ["Frogmite"] + ["Memnite"] * 4
        assert not any(c["tapped"] for c in t.own["battlefield"]) and not any(t.own["manaPool"])


def ritual(first, countered):
    from counter_smoke import main, cast_from_hand
    from land_smoke import table
    from pump_smoke import resolve
    spell, payoff = "Dark Ritual", "Scathe Zombies"
    with table({"Swamp": 20, spell: 20, payoff: 20}, first,
               opponent={"Island": 30, "Counterspell": 30}) as t:
        t.use("hand", "Swamp")
        if countered:
            for turn in (2, 4):
                main(t, turn)
                cast_from_hand(t, "Island")
            main(t, 5)
        creature = next("card:" + str(c["id"]) for c in t.own["hand"] if c["name"] == payoff)
        assert creature not in t.options
        t.use("hand", spell)
        item, = t.view["stackItems"]
        assert item["kind"] == "spell" and item["source"]["name"] == spell
        assert not any(t.own["manaPool"])
        if countered:
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, "Counterspell")
            t.choose("stack:" + str(item["id"]))
        resolve(t)
        assert t.own["graveyard"] == [spell] and "undo-mana" not in t.options
        t.choose("undo-mana", reject=True)
        if countered:
            assert not any(t.own["manaPool"]) and creature not in t.options
            assert t.opp["graveyard"] == ["Counterspell"]
        else:
            assert t.own["manaPool"] == [0, 0, 3, 0, 0, 0]
            t.choose(creature)
            assert not any(t.own["manaPool"])
            resolve(t)
            assert any(c["name"] == payoff for c in t.own["battlefield"])


if __name__ == "__main__":
    for side in (1,2):
        changeling(side)
        affinity(side)
        ritual(side, False)
        ritual(side, True)
        enemy_sweep(side)
        flying_sweep(side)
        sweep(side, False)
        sweep(side, True)
        for case in ("face","counter","double"):
            test(case, side, -812)
        test("face", side, -812, "modern", 1 if side == 1 else 3)
    # Synthetic decks exercise protocol metadata and life, not format legality.
    for i, fmt in enumerate(("standard", "pioneer", "modern", "premodern", "legacy",
                             "vintage", "pauper", "historic", "timeless")):
        test("face", i % 2 + 1, -812, fmt, 200 if i == 0 else i + 3)
