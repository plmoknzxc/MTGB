"""Exercise phase triggers, including delayed cleanup and upkeep ownership."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def check(name, spec, colors):
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("phase_")
    helper, cost = {
        "angel": ("Chaplain's Blessing", "W"), "griffin": ("Chaplain's Blessing", "W"),
        "descend": ("Shock", "R"), "discard": ("Wild Guess", "RR"),
        "power": ("Giant Growth", "G"), "beetle": ("Snakeskin Veil", "G"),
        "rootha": ("Revitalize", "WG"), "cat": ("Shuko", "G"),
        "aura": ("Pacifism", "WG"), "zombies": ("Walking Corpse", "BG"),
        "thalisse": ("Raise the Alarm", "WG"),
    }.get(kind, ("Memnite", ""))
    pool = {name: 12, helper: 4, "Mana Confluence": 44}
    if kind in ("zombies","sami","smelter"):
        pool.update({helper:18,"Mana Confluence":30})
    if kind == "descend":
        pool.update({"Memnite":18,"Mana Confluence":26})
    with table(pool, 1, life=100, opponent={"Forest":60}) as t:
        def ready(turn):
            until(t,lambda:t.seat==1 and t.view["turn"]==turn and t.view["phase"]=="MAIN1"
                  and t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
        required = len(colors)
        if kind=="dragon":
            required=6
        elif kind=="zombies":
            required=5
        elif kind in ("lands","pastures"):
            required+=2
        elif kind=="rootha":
            required+=len(cost)
        elif kind=="smelter":
            required+=1
        for i in range(required):
            turn = 1+2*i
            main(t,turn)
            if kind not in ("lands","pastures") or i<len(colors):
                t.use("hand","Mana Confluence")
            if i==0 and kind in ("descend","demon","raid","sami","smelter"):
                for _ in range(2 if kind in ("sami","smelter") else 1):
                    t.use("hand","Memnite")
                    main(t,turn)
            if i in (1,2) and kind=="zombies" or i==0 and kind=="cat":
                pay(t,cost)
                t.use("hand",helper)
                main(t,turn)
            if kind in ("lands","pastures") and i<required-1:
                until(t,lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,"Forest")
        if kind=="rootha":
            pay(t,cost)
            t.use("hand",helper)
            ready(turn)
        pay(t, colors)
        t.use("hand", name)
        assert t.view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        ready(turn)
        if kind=="cat":
            t.use("battlefield",helper)
            t.choose(key(permanent(t.own,name)))
            ready(turn)
        if kind in ("raid","sami"):
            until(t,lambda:t.request["kind"]=="InputAttack")
            for c in t.own["battlefield"]:
                if c["name"]=="Memnite":
                    t.choose(f"attack:{c['id']}:player:2")
            t.choose("ok")
        if kind in ("angel","griffin","descend","discard","power","beetle","aura","thalisse"):
            ready(turn+2)
            pay(t,cost)
            t.use("hand",helper)
            if kind in ("power","beetle","aura","descend"):
                t.choose(key(permanent(t.own,"Memnite" if kind=="descend" else name)))
            elif kind=="discard":
                t.choose(key(next(c for c in t.own["hand"] if c["name"]=="Mana Confluence")))
            ready(turn+2)
        def triggered():
            return any(it["source"]["name"]==name and it["kind"]=="trigger" for it in t.view["stackItems"])
        until(t, triggered)
        for view in t.frame["views"]:
            obj,=view["stackItems"]
            assert obj["source"]["printingKey"]==KEYS[name] and obj["description"]==spec["trigger"], obj
        if kind=="smelter":
            until(t,lambda:t.request["kind"]=="InputConfirm")
            assert "支付" in t.request["message"]
            t.choose("yes")
            artifacts=[key(c) for c in t.own["battlefield"] if c["name"]=="Memnite"]
            assert len(artifacts)==2 and set(artifacts)==set(t.options)
            t.choose(artifacts[1])
            if "ok" in t.options and t.request["kind"]=="InputSelectCardsFromList":
                t.choose("ok")
            assert [key(c) for c in t.own["battlefield"] if c["name"]=="Memnite"]==artifacts[:1]
            assert triggered()
        until(t,lambda:not triggered())
        _,amount,tapped=spec["ops"][0]
        if kind=="thalisse":
            amount=2
        seat=2 if kind=="pastures" else 1
        for view in t.frame["views"]:
            made=[c for c in view["players"][seat-1]["battlefield"] if c.get("token") and c.get("tokenSourcePrintingKey")==KEYS[name]]
            assert len(made)==len({c["id"] for c in made})==amount,(name,len(made),amount)
            for c in made:
                assert not c["printingKey"] and c["ownerSeat"]==seat and c["tapped"]==bool(tapped)
                if kind in ("kraken","forest"):
                    assert c["land"] and c["creature"]==(kind=="kraken")
                if kind!="forest":
                    pt = (2,2) if kind=="rootha" else tuple(map(int,CASES[name]["key"].split("_")[1:3]))
                    assert (c["power"],c["toughness"])==pt
        if kind in ("pirate","thopter"):
            until(t,lambda:t.view["stackCount"])
            item,=t.view["stackItems"]
            assert ("放逐" if kind=="pirate" else "牺牲") in item["description"], item["description"]
            until(t,lambda:not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
