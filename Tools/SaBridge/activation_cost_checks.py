"""Two-seat activation tests with controlled payment material on both sides."""
from equipment_smoke import key
from evasion_smoke import play_other
from land_smoke import table
from static_smoke import main, permanent


def mana(cost, second=False):
    import re
    symbols = re.findall(r"\{([WUBRG1-9]+(?:/[WUBRG])?)\}", cost)
    return "".join("G"*int(c) if c.isdigit() else c[-1 if second else 0] for c in symbols)


def check(name, spec, colors):
    from pipeline_smoke import pay, check_result, check_extended
    selector = spec["target"]
    payment = spec.get("payment", "")
    count = spec.get("paymentCount", 1)
    kind = payment.partition("/")[2].rstrip(">")
    tap = payment.startswith("tapXType")
    tapped = selector.startswith("Creature.tapped")
    ability = mana(spec["cost"])
    land = kind in ("Swamp", "Forest")
    if kind in ("Human", "Goblin", "Dwarf", "Elemental", "Beast.untapped"):
        helper, price = "Universal Automaton", "G"
    elif kind == "Enchantment":
        helper, price = "Fervor", "GGR"
    elif land:
        helper, price = kind, ""
    else:
        helper, price = "Memnite", ""
    copies = 20 if count > 1 else 4
    other = "Island" if selector == "Land" else "Memnite"
    total = max(len(colors), len(price), len(ability), 2 if kind == "Land" else 1)
    with table({name:12,helper:copies,"Mana Confluence":48-copies},1,life=40,opponent={other:60}) as t:
        t.use("hand","Mana Confluence")
        if not land and len(price)<=1:
            for _ in range(1 if kind=="Land" else min(count,3)):
                pay(t,price)
                t.use("hand",helper)
                main(t,1)
                if price and count>1:
                    break
        t.forward(lambda:t.seat==2 and t.view["turn"]==2 and t.view["phase"]=="MAIN1")
        play_other(t,other)
        turn=3
        main(t,turn)
        if land:
            t.use("hand",helper)
            turn+=2
            main(t,turn)
        for i in range(1,total):
            if i>1:
                turn+=2
                main(t,turn)
            t.use("hand","Mana Confluence")
            if i==1 and kind=="Beast.untapped":
                pay(t,price)
                t.use("hand",helper)
                turn+=2
                main(t,turn)
        if len(price)>1:
            pay(t,price)
            t.use("hand",helper)
            turn+=2
            main(t,turn)
        if count==4:
            t.use("hand",helper)
            main(t,turn)
        pay(t,colors)
        t.use("hand",name)
        main(t,turn)
        source=permanent(t.own,name)
        if "{T}" in spec["cost"] and spec["creature"]:
            assert key(source) not in t.options
        if tapped:
            t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
            t.choose(f"attack:{permanent(t.opp,other)['id']}:player:1")
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2")
            assert key(source) not in t.options
        main(t,turn+2)
        pay(t,ability)
        old=t.own
        source=permanent(old,name)
        dest=permanent(t.opp,other)
        player=selector in ("Player,Planeswalker","Any")
        group=selector=="Self" or selector.startswith("Seats:")
        if tapped:
            assert dest["tapped"]
        def start():
            t.use("battlefield",name)
            if not group:
                r=t.request
                assert r["kind"]=="InputSelectTargets" and r["abilityText"]==spec["cost"]+"："+spec["trigger"]
                t.choose("card:999999",reject=True)
                if tapped:
                    assert set(t.options)=={"cancel",key(dest)}
                t.choose("player:2" if player else key(dest))
        start()
        if payment:
            r=t.request
            assert r["kind"]=="InputSelectCardsFromList" and spec["cost"] in r["message"]
            assert r["minCount"]==r["maxCount"]==count and "ok" not in t.options
            assert not any(key(c) in t.options for c in t.opp["battlefield"])
            eligible=[c for c in old["battlefield"] if c["name"]==("Mana Confluence" if kind=="Land" else helper)]
            picks=eligible[-count:]
            assert len(picks)==count
            t.choose(key(dest),reject=True)
            for c in picks:
                assert "ok" not in t.options
                t.choose(key(c))
            assert "ok" in t.options
            t.choose("cancel")
            assert t.own==old and not t.view["stackCount"]
            start()
            for c in reversed(picks):
                t.choose(key(c))
            t.choose("ok")
            for view in t.frame["views"]:
                own=view["players"][0]
                ids={c["id"] for c in picks}
                assert len(own["graveyardCards"])==len(old["graveyardCards"])+(0 if tap else count)
                after={c["id"]:c for c in own["battlefield"]}
                for c in old["battlefield"]:
                    cid=c["id"]
                    if cid in ids and not tap:
                        assert cid not in after
                    else:
                        assert after[cid]["tapped"]==(c["tapped"] or cid in ids or
                            cid==source["id"] and "{T}" in spec["cost"])
        if player or group:
            return check_extended(t,name,spec,player)
        return check_result(t,name,spec,1,dest,source)
