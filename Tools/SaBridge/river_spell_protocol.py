"""Exercise ordinary spell casts and final zones on both clients."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from wave_protocol import _advance, _mana
from brook_spell_protocol import main

def check(name,spec):
    import river_profiles
    from pipeline_smoke import pay
    row=river_profiles.cases()[name]
    assert (spec["fixture"],spec["lane"])==(row["seq"],"spell")
    i=row["seq"]-7176
    land="Mana Confluence"
    ally=i in (0,2,14,15,19,23,24,28,49,54,64,72,81,84,86,88,90,99,103,105,111,119,124,126)
    pool={name:10,"Memnite":6,land:44} if ally else {name:12,land:48}
    opponent="Island" if i in (10,11,41,75,107) else "Ornithopter"
    other={opponent:60}
    if i in (46,50,33,85):
        opponent="Glorious Anthem" if i in (46,85) else "Rumbling Baloth"
        other={"Plains" if i in (46,85) else "Forest":36,opponent:24}
    with table(pool,1,life=40,opponent=other) as t:
        card=next(c for c in t.own["hand"] if c["name"]==name)
        assert card["printingKey"]==KEYS[name]
        if ally:
            t.use("hand","Memnite")
            main(t,1)
        colors=["R","W"] if i==123 else ["B"] if i==51 else ["G"] if i==121 else _mana(card)
        turns=max(len(colors),3 if i in (46,85) else 4 if i in (33,50) else 0)
        for j in range(turns):
            main(t,2*j+1)
            t.use("hand",land)
            t.forward(lambda:t.seat==2 and t.view["turn"]==2*j+2 and t.view["phase"]=="MAIN1")
            if i in (46,85,33,50):play_other(t,"Plains" if i in (46,85) else "Forest")
            if j+1==turns:play_other(t,opponent)
        main(t,2*turns+1)
        pay(t,colors)
        assert t.use("hand",name)["id"]==card["id"]
        seen=False
        for _ in range(96):
            if any(s["source"]["name"]==name and s["kind"]=="spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"]=="spell" and s["source"]["printingKey"]==KEYS[name] for s in view["stackItems"])
                seen=True
            elif seen and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
                for view in t.frame["views"]:
                    player=view["players"][0]
                    if i in (1,59,64,90,111):
                        assert any(c["printingKey"]==KEYS[name] for c in player["exileCards"])
                    else:
                        assert name in player["graveyard"]
                return
            if i in (64,90,111) and t.request["kind"]=="InputSelectCardsFromList" and t.options.get("confirm-cards")=="不选择":
                t.choose(next(k for k,v in t.options.items() if v=="蒙纳兽"))
                continue
            _advance(t)
        raise AssertionError((name,t.request["kind"],t.options))
