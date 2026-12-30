"""Replay combat window effects against a second human seat and public projections."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from evasion_smoke import play_other
from equipment_smoke import key


def stack(t, name, spec):
    for view in t.frame["views"]:
        item = view["stackItems"][0]
        assert item["source"]["printingKey"] == KEYS[name]
        assert item["description"] == spec["trigger"], item["description"]


def fragile(name, spec, colors):
    from pipeline_smoke import pay
    with table({name:12, "Giant Growth":12, "Mana Confluence":36}, 1) as t:
        for i in range(len(colors)):
            main(t, 1 + i*2)
            t.use("hand", "Mana Confluence")
        pay(t, colors)
        t.use("hand", name)
        turn = 1 + 2 * len(colors)
        main(t, turn)
        host = permanent(t.own, name)
        assert host["printingKey"] == KEYS[name]
        t.use("hand", "Giant Growth")
        t.choose("cancel")
        assert permanent(t.own, name) == host and not t.view["stackCount"]
        t.use("hand", "Giant Growth")
        t.choose(key(host))
        stack(t, name, spec)
        assert t.view["stackCount"] == 2
        t.forward(lambda: t.view["stackCount"] == 1)
        for view in t.frame["views"]:
            assert name in view["players"][0]["graveyard"]
            assert all(c["id"] != host["id"] for c in view["players"][0]["battlefield"])
        main(t, turn)
        assert "Giant Growth" in t.own["graveyard"]


def repeat_token(name, spec, colors):
    from pipeline_smoke import pay
    payment = spec["cost"].split()
    tap = payment[-1] == "T"
    cost = [s for s in payment if s != "T" and not s.isdigit()]
    cost += ["G"] * int(payment[0])
    _, power, toughness, *_ = spec["target"].split("_")
    with table({name: 8, "Mana Confluence":52}, 1, life=40) as t:
        total = max(len(colors),len(cost))
        for i in range(total):
            main(t, 1 + i*2)
            t.use("hand", "Mana Confluence")
        pay(t, colors)
        t.use("hand", name)
        for i in range(2):
            turn = 1 + (total+i)*2
            main(t, turn)
            source = permanent(t.own, name)
            assert key(source) in t.options
            pay(t, cost)
            t.use("battlefield", name)
            stack(t, name, spec)
            assert permanent(t.own, name)["tapped"] == tap
            main(t, turn)
            for view in t.frame["views"]:
                tokens = [c for c in view["players"][0]["battlefield"] if c.get("token")]
                assert len(tokens) == i+1
                for token in tokens:
                    assert token["tokenSourcePrintingKey"] == KEYS[name]
                    assert token["ownerSeat"] == 1 and not token["tapped"]
                    assert (token["power"],token["toughness"]) == (int(power), int(toughness))


def check(name, spec, colors):
    from pipeline_smoke import pay
    mode = spec["target"]
    if mode == "fragile":
        return fragile(name, spec, colors)
    _, dx, dy = spec["ops"][0]
    combat = mode in ("fog", "attacking", "blocking")
    host = {"White": "Savannah Lions", "White+YouCtrl": "Savannah Lions",
            "Black": "Walking Corpse"}.get(mode, "Memnite")
    with table({name:12, host:12, "Mana Confluence":36}, 1, opponent={"Memnite":60}) as t:
        t.use("hand", "Mana Confluence")
        if host == "Walking Corpse":
            main(t, 3)
            t.use("hand", "Mana Confluence")
            pay(t, ["B", "G"])
        elif host == "Savannah Lions":
            pay(t, ["W"])
        t.use("hand", host)
        start = 3 if host == "Walking Corpse" else 1
        t.forward(lambda: t.seat == 2 and t.view["turn"] == start + 1 and t.view["phase"] == "MAIN1")
        play_other(t, "Memnite")
        turn = 1 + 2 * (max(len(colors), start//2 + 2) - 1)
        for current in range(start + 2, turn + 1, 2):
            main(t, current)
            t.use("hand", "Mana Confluence")
        a, b = permanent(t.own, host), permanent(t.opp, "Memnite")
        if combat:
            t.forward(lambda: t.request["kind"] == "InputAttack")
            t.choose(f"attack:{a['id']}:player:2")
            t.choose("ok")
            t.forward(lambda: t.request["kind"] == "InputBlock")
            t.choose(f"block:{b['id']}:{a['id']}")
            t.choose("ok")
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
        pay(t, colors)
        t.use("hand", name)
        stack(t, name, spec)
        t.forward(lambda: t.view["stackCount"] == 0)
        for view in t.frame["views"]:
            for i, before in enumerate((a,b)):
                applies = (mode == "blocking" and i == 1 or
                           mode in ("attacking","White","White+YouCtrl","Black") and i == 0 or
                           mode in ("nonElf","nonWhite","nonBlack"))
                x = before["power"] + (dx if applies else 0)
                y = before["toughness"] + (dy if applies else 0)
                seat = view["players"][i]
                if y <= 0:
                    assert before["name"] in seat["graveyard"]
                else:
                    after = permanent(seat, before["name"])
                    assert (after["power"], after["toughness"]) == (x,y)
        if mode == "fog":
            main(t, turn + 2)
            assert permanent(t.own, host)["id"] == a["id"]
            assert permanent(t.opp, "Memnite")["id"] == b["id"]
