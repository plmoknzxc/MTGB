"""Verify loyalty and split declarations over the original MTGB duel protocol."""
from land_smoke import table
from counter_smoke import main, cast_from_hand
from static_smoke import permanent

WALKER = "Teferi, Time Raveler"
LION = "Savannah Lions"
DOG = "Isamaru, Hound of Konda"


def cast(t):
    for i in range(1, 6):
        main(t, i)
        cast_from_hand(t, "Tundra" if i%2 else "Plains")
        if not i%2:
            cast_from_hand(t, LION)
    cast_from_hand(t, WALKER)
    t.forward(lambda: not t.view["stackCount"])
    w = permanent(t.own, WALKER)
    assert w["planeswalker"] and w["loyalty"] == 4 and not w["creature"]
    return w


def ability(t, n):
    w = t.use("battlefield", WALKER)
    assert t.request["message"] == "getAbilityToPlay"
    assert t.request["sourceCard"] == w
    assert t.options["choice:0"].startswith("+1:")
    assert ("choice:1" in t.options) == (w["loyalty"] >= 3)
    t.choose("choice:"+str(n))


def minus(side, target):
    with table({"Tundra":30, WALKER:30}, side, opponent={"Plains":30, LION:30}) as t:
        w = cast(t)
        original = t.own
        ability(t, 1)
        assert t.request["kind"] == "InputSelectTargets"
        assert t.request["minCount"] == 0 and t.request["maxCount"] == 1
        assert set(t.options) == {"cancel", "ok"} | {"card:"+str(c["id"]) for c in t.opp["battlefield"] if c["creature"]}
        t.choose("card:"+str(w["id"]), reject=True)
        t.choose("cancel")
        assert original == t.own
        ability(t, 1)
        t.choose("card:"+str(permanent(t.opp,LION)["id"]) if target else "ok")
        entry, = t.view["stackItems"]
        assert entry["kind"] == "ability" and "抓一张牌" in entry["description"]
        assert len(entry["targets"]) == int(target)
        assert permanent(t.own, WALKER)["loyalty"] == 1
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["handCount"] == original["handCount"]+1
        assert sum(c["name"]==LION for c in t.opp["battlefield"]) == 2-int(target)
        assert "card:"+str(w["id"]) not in t.options
        main(t,7)
        ability(t, 0)
        assert permanent(t.own, WALKER)["loyalty"] == 2


def attack(t):
    w = cast(t)
    ability(t, 0)
    assert "闪现" in t.view["stackItems"][0]["description"]
    t.forward(lambda: t.request["kind"]=="InputAttack")
    assert t.seat != t.first
    attackers = [c["id"] for c in t.opp["battlefield"] if c["creature"]]
    a, b = attackers
    to_walker = f'attack:{a}:card:{w["id"]}'
    to_player = f"attack:{b}:player:{t.first}"
    t.choose(to_walker)
    assert not any(c["attacking"] for c in t.opp["battlefield"])
    t.choose("reset-attacks")
    t.choose(to_walker)
    t.choose(to_player)
    preview = t.frame["views"][t.seat-1]["players"][t.seat-1]["battlefield"]
    expected = {a:("card",w["id"]),b:("player",t.first)}
    for c in preview:
        if c["id"] in expected:
            assert c["attacking"] and (c["defenderKind"],c["defenderId"])==expected[c["id"]]
    t.choose("ok")
    assert {c["id"]:(c["defenderKind"],c["defenderId"]) for c in t.opp["battlefield"] if c["attacking"]} == expected
    main(t,7)
    assert t.own["life"]==18 and permanent(t.own,WALKER)["loyalty"]==3
    cast_from_hand(t, WALKER)
    t.forward(lambda: t.request["kind"]=="InputSelectCardsFromList")
    assert "传奇" in t.request["message"]
    keep = next(o for o in t.request["options"] if o.get("card",{}).get("loyalty")==4)
    t.choose(keep["id"])
    t.choose("ok")
    assert permanent(t.own,WALKER)["loyalty"]==4 and WALKER in t.own["graveyard"]


def legend(side, keep_old):
    with table({"Plains":30, DOG:30}, side) as t:
        main(t,1)
        cast_from_hand(t,"Plains")
        cast_from_hand(t,DOG)
        main(t,3)
        old = permanent(t.own,DOG)["id"]
        cast_from_hand(t,DOG)
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.seat == side and "传奇" in t.request["message"]
        choices = t.request["options"]
        assert len(choices) == 2 and "ok" not in t.options
        assert {o["card"]["id"] for o in choices} == {c["id"] for c in t.own["battlefield"] if c["name"] == DOG}
        t.choose("card:"+str(permanent(t.own,"Plains")["id"]), reject=True)
        keep = next(o for o in choices if (o["card"]["id"] == old) == keep_old)
        t.choose(keep["id"])
        t.choose("ok")
        survivor, = [c for c in t.own["battlefield"] if c["name"] == DOG]
        assert survivor["id"] == keep["card"]["id"] and survivor["summoningSick"] != keep_old
        assert t.own["graveyard"] == [DOG] and not t.view["stackCount"]


def bot_legend(side):
    with table({"Island":60}, side, opponent={"Plains":30, DOG:30}, ai=True) as t:
        main(t,1)
        t.use("hand","Island")
        main(t,3)
        old = permanent(t.opp,DOG)["id"]
        t.use("hand","Island")
        main(t,5)
        assert permanent(t.opp,DOG)["id"] == old and not t.opp["graveyard"]
        assert t.own["life"] == 18


def simultaneous_deaths(side):
    name = "Kaervek, the Spiteful"
    deck = {"Swamp":34, name:26}
    with table(deck, side, opponent=deck) as t:
        for turn in range(1,10):
            main(t,turn)
            if turn <= 8:
                cast_from_hand(t,"Swamp")
            if turn >= 7:
                cast_from_hand(t,name)
        t.forward(lambda: not t.view["stackCount"])
        assert t.request["kind"] == "InputPassPriority"
        assert t.own["graveyard"] == [name,name] and t.opp["graveyard"] == [name]
        assert all(c["name"] != name for p in (t.own,t.opp) for c in p["battlefield"])


def bot_attack(side):
    with table({"Tundra":30,WALKER:30}, side, opponent={"Plains":30,LION:30}, ai=True) as t:
        for turn in (1,3,5):
            main(t,turn)
            t.use("hand","Tundra")
        t.use("hand",WALKER)
        t.forward(lambda: not t.view["stackCount"])
        w = permanent(t.own,WALKER)
        ability(t,0)
        t.forward(lambda: any(c["attacking"] for c in t.opp["battlefield"]))
        attackers = [c for c in t.opp["battlefield"] if c["attacking"]]
        assert len(attackers)==3
        assert all((c["defenderKind"],c["defenderId"])==("card",w["id"]) for c in attackers)
        life = t.own["life"]
        main(t,7)
        assert WALKER in t.own["graveyard"] and t.own["life"] == life


if __name__ == "__main__":
    for seat in (1,2):
        for target in (False,True):
            minus(seat,target)
            legend(seat,target)
        bot_legend(seat)
        simultaneous_deaths(seat)
        with table({"Tundra":30, WALKER:30}, seat, opponent={"Plains":30, LION:30}) as t:
            attack(t)
        bot_attack(seat)
        print("PASS loyalty, optional targets, walker combat and legends", seat)
