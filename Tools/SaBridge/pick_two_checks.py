"""Real-seat regression for Pick 2 and reviewed variants. Rust covers branch matrices."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import table
from static_smoke import main, permanent
from limited_window_checks import resolve


def discard(t, name):
    before = t.opp["handCount"]
    assert t.request["kind"] == "RevealCards" and t.seat == 1
    shown = t.request["previewCards"]
    assert len(shown) == before
    t.choose("confirm-cards")
    assert t.request["kind"] == "InputSelectCardsFromList"
    cards = {o["id"]:o["card"]["name"] for o in t.request["options"] if "card" in o}
    assert cards == {key(c):c["name"] for c in shown if name == "Coercion" or c["name"] != "Island"}
    if cards:
        assert "ok" not in t.options
        t.choose("ok", reject=True)
        for card in shown:
            if key(card) not in cards:
                t.choose(key(card), reject=True)
                break
        picked = next(iter(cards))
        t.choose(picked)
    life = t.own["life"]
    t.choose("ok")
    assert not t.view["stackCount"] and t.opp["handCount"] == before - bool(cards)
    assert t.own["life"] == life - (2 if name == "Thoughtseize" else 0)
    if cards:
        assert t.opp["graveyardCards"][-1]["name"] == cards[picked]


def check(name, spec, colors):
    from pipeline_smoke import pay
    case = spec["target"]
    helper = "Memnite"
    enemy = {"Memnite":60}
    if case == "HandPick":
        valid = {"Encroach":"Mana Confluence", "Psychic Spear":"Kami of Ancient Law",
                 "Duress":"Shock"}.get(name, "Memnite")
        enemy = {valid:30,"Island":30}
    if case == "Throw":
        helper = "Raging Goblin"
    if case in ("DamageMill", "Prevent"):
        helper = "Shock"
    with table({name:12, helper:4, "Mana Confluence":44}, 1, life=60, opponent=enemy) as t:
        for i in range(max(len(colors), 2 if case == "Throw" else 1)):
            turn = 2*i+1
            main(t, turn)
            t.use("hand","Mana Confluence")
            if i == 0:
                if case == "Throw":
                    pay(t,"R")
                if helper != "Shock" and case not in ("HandPick", "Satchel", "CatchUp"):
                    t.use("hand",helper)
                    resolve(t)
                if case in ("CatchUp", "FreezeTwo"):
                    second(t)
                    play_other(t,"Memnite")
        pay(t,colors)
        before = t.own["life"]
        t.use("hand",name)
        if case == "FreezeTwo":
            assert t.request["kind"] == "InputSelectCardsFromList" and t.request["maxCount"] == 2
            assert "ok" in t.options
            t.choose(key(permanent(t.own,helper)))
            t.choose(key(permanent(t.opp,helper)))
            assert t.request["selectedCount"] == 2
            t.choose("ok")
        elif case in ("Shield","Bypass","Freeze","Web","RegenAura"):
            assert t.request["kind"] == "InputSelectTargets"
            t.choose(key(permanent(t.own,helper)))
        elif case in ("Throw","HandPick"):
            assert t.request["kind"] == "InputSelectTargets"
            t.choose("player:2")
            if case == "Throw":
                assert t.request["kind"] == "InputSelectCardsFromList"
                t.choose(key(permanent(t.own,helper)))
                t.choose("ok")
                assert not any(c["name"] == helper for c in t.own["battlefield"])
        resolve(t)
        if case == "HandPick":
            discard(t,name)
        elif case == "Throw":
            assert t.opp["life"] == (55 if name == "Goblin Grenade" else 59)
        elif case == "Shield":
            assert set(t.options.values()) == {"红色","绿色","蓝色","白色","黑色"}
            t.choose(next(k for k,v in t.options.items() if v == "红色"))
            assert "PROTECTION" in permanent(t.own,helper)["keywords"]
        elif case == "Ring":
            assert t.view["stackCount"] == 1
            resolve(t)
            assert t.own["exileCount"] == 1 and t.own["exileCards"][0]["name"] == helper
        elif case == "Angel":
            assert t.request["kind"] == "InputSelectTargets"
            assert key(permanent(t.own,name)) not in t.options
            t.choose(key(permanent(t.own,helper)))
            resolve(t)
            assert "INDESTRUCTIBLE" in permanent(t.own,helper)["keywords"]
        elif case in ("Freeze","FreezeTwo"):
            if case == "FreezeTwo":
                assert permanent(t.opp,helper)["tapped"]
            main(t,turn+2)
            assert permanent(t.own,helper)["tapped"]
            main(t,turn+4)
            assert not permanent(t.own,helper)["tapped"]
        elif case == "CatchUp":
            assert t.own["life"] == before+6
            assert sum(c["name"] == "Soldier Token" for c in t.own["battlefield"]) == 3
        elif case == "Satchel":
            main(t,turn+2)
            pay(t,"GG")
            t.use("battlefield",name)
            size = t.own["libraryCount"]
            resolve(t)
            assert t.request["kind"] == "RevealCards" and t.seat == 2
            assert [c["name"] for c in t.request["previewCards"]] == ["Mana Confluence"]
            t.choose("confirm-cards")
            assert t.own["libraryCount"] == size-1 and len(t.own["battlefield"]) == 5
        elif case in ("Prevent","DamageMill"):
            main(t,turn+2)
            pay(t,"R")
            life = t.own["life"]
            t.use("hand","Shock")
            if case == "DamageMill":
                t.choose(key(permanent(t.own,name)))
                resolve(t)
                assert t.view["stackItems"][0]["description"] == spec["trigger"]
                size = t.own["libraryCount"]
                resolve(t)
                assert t.own["libraryCount"] == size-2
            else:
                t.choose("player:1")
                resolve(t)
                assert t.own["life"] == (life if name == "Personal Sanctuary" else life-2)
        elif case == "RegenAura":
            assert permanent(t.own,helper)["power"] == 3
            main(t,turn+2)
            if name == "Molting Snakeskin":
                for step in (turn+2,turn+4):
                    main(t,step)
                    t.use("hand","Mana Confluence")
            pay(t,"BGG" if name == "Molting Snakeskin" else "GG")
            t.use("battlefield",helper)
            assert t.view["stackCount"] == 1
            resolve(t)
        elif case == "Web":
            t.forward(lambda: t.view["turn"] > turn or t.request["kind"] == "InputAttack")
            assert t.view["turn"] > turn
        elif case in ("Tunneler","Bypass"):
            if case == "Tunneler":
                main(t,turn+2)
                if name == "Sneaking Guide":
                    t.use("hand","Mana Confluence")
                    pay(t,"GG")
                t.use("battlefield",name)
                assert t.request["kind"] == "InputSelectTargets"
                t.choose(key(permanent(t.own,helper)))
                resolve(t)
                assert permanent(t.own,name)["tapped"]
            t.forward(lambda: t.request["kind"] == "InputAttack")
            assert "attack:"+str(permanent(t.own,helper)["id"])+":player:2" in t.options
        else:
            raise AssertionError(name)
