"""Exercise the existing combat UI contract with real SA declarations and damage."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def check(name, spec, colors):
    from pipeline_smoke import pay
    from token_event_checks import destroy
    kind = spec["target"][7:]
    helper = {"delirium": "Tome Scour", "power": "Giant Growth", "enrage": "Shock"}.get(kind, "Memnite")
    pool = {name: 12, helper: 4, "Mana Confluence": 44}
    if kind == "delirium":
        pool.update({"Mana Confluence": 26, "Memnite": 6, "Shock": 6, "Rumbling Baloth": 6})
    if kind == "marshal":
        pool.update({"Mana Confluence": 24, "Memnite": 24})
    defend = kind == "kazuul"
    opponent = {"Memnite":20,"Plains":40} if defend else {"Swamp":30,"Murder":30}
    other = kind in {"rooftop", "militia", "planet", "klingon"}
    with table(pool, 1, life=100, opponent=opponent) as t:
        for i in range(len(colors)):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if not i and (other or kind in ("marshal", "wolves")):
                for _ in range(2 if kind=="marshal" else 1):
                    t.use("hand", helper)
                    main(t, turn)
            if not i and kind == "delirium":
                pay(t, "U")
                t.use("hand", helper)
                t.choose("player:1")
                main(t, turn)
                assert len({c["name"] for c in t.own["graveyardCards"]}) == 4
            if defend:
                until(t, lambda: t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1" and t.seat==2)
                play_other(t, "Plains")
                if not i:
                    play_other(t, "Memnite")
                main(t,turn+2)
        if defend:
            turn += 2
        pay(t, colors)
        t.use("hand", name)
        assert t.view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        main(t, turn)
        if kind=="wolves":
            destroy(t, helper)
            turn += 4
        if not defend:
            main(t, turn+2)
        if kind=="harrier":
            t.use("hand","Mana Confluence")
        if kind=="enrage":
            pay(t,"R")
            t.use("hand", "Shock")
            t.choose(key(permanent(t.own, name)))
        else:
            if kind=="power":
                pay(t,"G")
                t.use("hand",helper)
                t.choose(key(permanent(t.own,name)))
                main(t,turn+2)
            until(t,lambda:t.request["kind"]=="InputAttack" and t.seat==(2 if defend else 1))
            if other or defend or kind=="marshal":
                ids=[c["id"] for c in (t.opp if defend else t.own)["battlefield"] if c["name"]=="Memnite"]
            else:
                ids=[]
            if not other and not defend:
                ids.append(permanent(t.own,name)["id"])
            assert len(ids)==(3 if kind=="marshal" else 1)
            for i in ids:
                t.choose(f"attack:{i}:player:{1 if defend else 2}")
            t.choose("ok")

        def triggered():
            return any(it["source"]["name"] == name and it["kind"] == "trigger" for it in t.view["stackItems"])
        until(t,triggered)
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
            assert not any(c.get("token") for c in v["players"][0]["battlefield"])
        if kind in ("militia","harrier","kazuul"):
            until(t,lambda:t.request["kind"]=="InputConfirm")
            assert t.seat==(2 if defend else 1) and "支付" in t.request["message"]
            t.choose("no" if defend else "yes")
        until(t,lambda:not triggered())
        _, amount, tapped=spec["ops"][0]
        attacking=kind in {"militia","worf","wolves","harrier","twin","bird","delirium","cats","klingon"}
        for v in t.frame["views"]:
            made=[c for c in v["players"][0]["battlefield"] if c.get("token")]
            assert len(made)==len({c["id"] for c in made})==amount
            for c in made:
                assert c["tokenSourcePrintingKey"]==KEYS[name] and not c["printingKey"]
                assert c["ownerSeat"]==1 and c["tapped"]==bool(tapped)
                assert c["attacking"]==attacking and c["defenderId"]==(2 if attacking else 0)
                if kind=="planet":
                    assert c["land"] and not c["creature"] and "法术力" in c["currentRules"]
                else:
                    pt = CASES[name]["key"].split("_")[1:3]
                    assert (c["power"],c["toughness"])==((3,4) if kind=="twin" else tuple(map(int,pt)))
        if kind in ("harrier","twin"):
            until(t,lambda:t.view["stackCount"])
            for v in t.frame["views"]:
                assert v["stackItems"][0]["description"]=="在战斗结束时牺牲该衍生物。", v["stackItems"][0]["description"]
            until(t,lambda:t.view["phase"]=="MAIN2")
            assert not any(c.get("token") for c in t.own["battlefield"])
        if kind=="planet":
            assert key(made[0]) not in t.options
            main(t,turn+4)
            old=t.own
            t.choose(key(made[0]))
            t.color("B")
            assert t.own["manaPool"][2]==1
            t.choose("undo-mana")
            assert t.own==old
