"""Follow the same printed source from the opening grip through both seats' stacks."""
from delta_spell_protocol import LAND, ROCK, MOTH, advance, mana_colors, main
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay

RESPONSE = {9303,9306,9334,9346,9353,9360,9366,9387,9393,9423,9441,9443,9445,
            9446,9449,9452,9472,9489,9502,9503,9504,9517,9530,9535,9541,9602,
            9604,9631,9655,9710}
ATTACK = {9294,9305,9307,9332,9342,9389,9410,9463,9469,9488,9498,9538,9647,9694}
TAPPED = {9305,9469,9488,9647}
EXILE = {9300,9331,9369,9377,9418,9454,9456,9461,9501,9564,9573,9591,9640,9708,9715}
GRAVE = {9319,9337,9359,9362,9374,9413,9431,9464,9505,9532,9543,9560,9565,
         9571,9575,9586,9592,9593,9595,9596,9616,9618,9672,9686,9708}
ALLY = {9297,9303,9315,9320,9370,9403,9457,9507,9513,9527,9547,9551,9606,9607,
        9608,9623,9629,9654,9689,9691,9714,9715,9588}
LEGEND = {9551,9691,9715}


def resolve(t, name, i):
    seen = False
    ordered = False
    undid = False
    kept = 0
    for _ in range(110):
        if any(c["kind"] == "spell" and c["source"]["name"] == name for c in t.view["stackItems"]):
            for v in t.frame["views"]:
                assert any(c["kind"] == "spell" and c["source"]["printingKey"] == KEYS[name]
                           for c in v["stackItems"])
            if not seen:
                before=t.own["libraryCount"]
                grip=t.own["handCount"]
            seen = True
        elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            for v in t.frame["views"]:
                p = v["players"][0]
                if i==9413:
                    assert name not in p["graveyard"] and p["libraryCount"]==before+1
                elif i==9544:
                    assert ordered and undid and p["libraryCount"] == before
                    assert p["handCount"]==grip+1 and any(c["name"]==name for c in t.own["hand"])
                elif i in EXILE:
                    assert any(c["printingKey"] == KEYS[name] for c in p["exileCards"]), name
                    if i == 9456:
                        assert p["libraryCount"] == before - 5
                        assert p["handCount"] == grip + 5 - kept
                else:
                    assert name in p["graveyard"], (name,p["graveyard"])
            return
        if i == 9544 and t.request["kind"] == "OrderCards":
            picks = [c for c in t.request["options"] if c["id"].startswith("card:")]
            selection = [c for c in picks if c.get("selected")]
            assert len(picks) == 3
            assert sorted(c["order"] for c in selection) == list(range(1, 1+len(selection)))
            assert ("draw-three" in t.options) == (not selection)
            assert ("confirm-cards" in t.options) == (len(selection) == 3)
            if len(selection) == 1 and not undid:
                t.choose(selection[0]["id"])
                assert "draw-three" in t.options and t.request["selectedCount"] == 0
                undid = True
            elif len(selection) == 3:
                ordered = True
                t.choose("confirm-cards")
            else:
                t.choose(next(c["id"] for c in reversed(picks) if not c.get("selected")))
        elif i == 9456 and t.request["kind"] == "InputSelectCardsFromList":
            if not kept:
                t.choose(next(k for k in t.options if k.startswith("card:")))
                kept = 1
            else:
                t.choose("confirm-cards")
        elif i == 9303 and not seen and t.seat == 2 and t.request["kind"] == "InputSelectTargets":
            t.choose("card:" + str(t.own["battlefield"][0]["id"]))
        else:
            advance(t,i)
    raise AssertionError((name,t.request["kind"],t.options))


def check(name,spec):
    import nova_profiles
    r=nova_profiles.cases()[name]
    i=r["seq"]
    assert (spec["fixture"],spec["lane"])==(i,"spell")
    helper={9337:"Walking Corpse",9672:"Shock"}.get(i,ROCK)
    if i in LEGEND:
        helper="Isamaru, Hound of Konda"
    pool={name:10,helper:6,LAND:44} if i in ALLY|GRAVE|{9395} else {name:12,LAND:48}
    foe=ROCK if i in ATTACK|{9306,9530,9535,9710} else MOTH
    other_land=None
    if i in RESPONSE and foe!=ROCK:
        foe="Shock"
        other_land="Mountain"
    if i in (9384,9583):foe="Rumbling Baloth";other_land="Forest"
    if i==9497:foe="Glorious Anthem";other_land="Plains"
    if i==9439:foe="Raging Goblin";other_land="Mountain"
    other={other_land:36,foe:24} if other_land else {foe:60}
    if i==9380:foe="Glorious Anthem";other_land="Plains";other={"Plains":30,foe:15,ROCK:15}
    if i in (9491,9652,9700,9465):foe=ROCK;other={foe:60}
    if i==9619:foe=ROCK;other_land="Mountain";other={"Mountain":36,foe:24}
    if i==9440:foe="Shock";other_land="Mountain";other={"Mountain":36,foe:24}
    reserve={9331:"Divination",9369:"Shock",9377:ROCK,9461:"Tidehollow Strix",9501:ROCK}
    with table(pool,1,life=40,opponent=other,reserve={reserve[i]:1} if i in reserve else None) as t:
        card=next(c for c in t.own["hand"] if c["name"]==name)
        assert card["printingKey"]==KEYS[name]
        colors=mana_colors(card,1)
        if i in ALLY-LEGEND:
            t.use("hand",helper)
            main(t,1)
        if i in LEGEND: colors.append("W")
        if i==9693: colors+=["G"]*3
        if i==9434: colors.append("B")
        turns=max(len(colors),4 if other_land else 1)
        for j in range(turns):
            main(t,2*j+1)
            t.use("hand",LAND)
            t.forward(lambda:t.seat==2 and t.view["turn"]==2*j+2 and t.view["phase"]=="MAIN1")
            if other_land and j<4:play_other(t,other_land)
            if j+1==turns:
                if i in (9380,9491,9652,9700):
                    play_other(t,ROCK)
                    t.forward(lambda:t.seat==2 and not t.view["stackCount"])
                if i==9380:
                    play_other(t,ROCK)
                    t.forward(lambda:t.seat==2 and not t.view["stackCount"])
                play_other(t,foe)
                if i==9440:advance(t,i)
                if i in RESPONSE:
                    for _ in range(12):
                        if t.view["stackCount"]:break
                        if i==9303 and t.request["kind"]=="InputSelectTargets":
                            t.choose("card:"+str(t.own["battlefield"][0]["id"]))
                        else:advance(t,i)
                    assert t.view["stackCount"]==1
                    t.forward(lambda:t.seat==1 and t.view["stackCount"])
                    pay(t,colors)
                    t.use("hand",name)
                    return resolve(t,name,i)
        turn=2*turns+1
        main(t,turn)
        if i in GRAVE:
            for _ in range(160):
                if helper in t.own["graveyard"]:break
                if t.seat==1 and t.request["kind"]=="InputSelectCardsFromList":
                    use=next((c for c in t.own["hand"] if c["name"]==helper and f"card:{c['id']}" in t.options),None)
                    if use and "confirm-cards" not in t.options and "ok" not in t.options:
                        t.choose(f"card:{use['id']}")
                        continue
                advance(t,i)
            assert helper in t.own["graveyard"],(name,t.options)
            turn=t.view["turn"]+1
            main(t,turn)
        if i in LEGEND:
            pay(t,[colors.pop()])
            t.use("hand",helper)
            main(t,turn)
        if i in ATTACK:
            t.forward(lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            if i in TAPPED:
                main(t,turn+2)
            else:t.forward(lambda:t.seat==1)
        pay(t,colors)
        if i==9395:
            t.use("hand",helper)
            t.forward(lambda:t.seat==1 and t.view["stackCount"]==1)
        assert t.use("hand",name)["id"]==card["id"]
        resolve(t,name,i)
