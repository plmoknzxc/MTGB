"""Check each printing on both seats, including conditional back-face costs."""
from land_smoke import table, KEYS
from static_smoke import main, permanent


def land(name, face):
    for seat in (1, 2):
        for pay in ([False, True] if face["life"] else [False]):
            with table({name:60}, seat) as t:
                t.use("hand",name)
                if face["life"]:
                    assert t.request["kind"] == "InputConfirm"
                    t.choose("yes" if pay else "no")
                c, = t.own["battlefield"]
                assert c["land"] and c["backFace"] and c["name"] == face["name"]
                assert c["printingKey"] == KEYS[name] and c["tapped"] != pay
                assert t.own["life"] == 20 - (face["life"] if pay else 0)
                if not pay:
                    main(t,3)
                before=t.own
                for color in face["color"]:
                    t.use("battlefield",face["name"])
                    if len(face["color"]) > 1:
                        assert set(t.options.values()) == {"取消", *("{"+x+"}" for x in face["color"])}
                        t.choose("cancel")
                        assert t.own == before
                        t.use("battlefield",face["name"])
                        t.color(color)
                    assert t.own["manaPool"] == [int(x == color) for x in "WUBRGC"]
                    t.choose("undo-mana")
                    assert t.own == before


def cast(t, name, spec):
    before=t.own
    card=t.use("hand",name)
    if spec.get("landFace") and t.request["kind"]=="dialog":
        assert t.request["message"]=="getAbilityToPlay"
        faces=[o for o in t.request["options"] if "castingFace" in o]
        assert [o["faceKind"] for o in faces]==["mdfc-front","mdfc-back"]
        assert [o["castingFace"]["name"] for o in faces]==[name,spec["landFace"]["name"]]
        assert all(o["castingFace"]["printingKey"]==KEYS[name] for o in faces)
        t.choose("cancel")
        assert t.own==before
        t.choose("card:"+str(card["id"]))
        t.choose(faces[0]["id"])


def check_extended(name, spec, colors):
    from pipeline_smoke import pay
    helper = "Memnite"
    rebirth = name == "Malakir Rebirth"
    borrow = name == "Song-Mad Treachery"
    pool = {name:12, helper:4, "Mana Confluence":44}
    if rebirth:
        pool.update({"Mana Confluence":28, "Shock":16})
    cost = "".join(sym[0] for sym in colors)
    turns = len(cost) + int(rebirth)
    with table(pool, 1, life=40, opponent={helper:60}) as t:
        for i in range(turns):
            turn = 1 + 2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
            if borrow and not i:
                t.forward(lambda:t.seat==2 and t.view["phase"]=="MAIN1" and t.view["turn"]==2)
                card = t.frame["views"][1]["players"][1]["hand"][0]
                t.choose("card:"+str(card["id"]))
        if not borrow:
            t.use("hand",helper)
        main(t,turn)
        target = permanent(t.opp if borrow else t.own,helper)
        pay(t,cost + ("R" if rebirth else ""))
        life, size = t.own["life"], t.own["handCount"]
        cast(t,name,spec)
        if spec["event"] == "target_spell":
            assert t.request["kind"] == "InputSelectTargets" and t.request["message"] == spec["trigger"]
            t.choose("card:"+str(target["id"]))
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
            if spec["event"] != "static":
                assert item["description"] == spec["trigger"]
        main(t,turn)
        unit = permanent(t.own,helper)
        assert unit["id"] == target["id"]
        if name == "Blackbloom Rogue":
            rogue = permanent(t.own,name)
            assert (rogue["power"],rogue["toughness"]) == (2,3) and "MENACE" in rogue["keywords"]
        elif name == "Sea Gate Restoration":
            assert t.own["handCount"] == size*2-1 > 7
            main(t,turn+2)
            assert t.own["handCount"] == size*2
        elif borrow:
            assert "HASTE" in unit["keywords"] and not unit["tapped"]
            main(t,turn+2)
            assert permanent(t.opp,helper)["id"] == unit["id"]
        elif rebirth:
            assert t.own["life"] == life-2
            t.use("hand","Shock")
            t.choose("card:"+str(target["id"]))
            t.forward(lambda:any(i["kind"]=="trigger" for i in t.view["stackItems"]))
            main(t,turn)
            returned = permanent(t.own,helper)
            assert returned["id"] != target["id"] and returned["tapped"]
        elif spec["ops"][0][0] == "Aura":
            assert permanent(t.own,name)["printingKey"] == KEYS[name]
            assert (unit["power"],unit["toughness"]) == (3,3)
            assert set(unit["keywords"]) == ({"FLYING","LIFELINK"} if name=="Glasswing Grace" else set())
        else:
            counter = name=="Revitalizing Repast"
            assert counter or name=="Legion Leadership"
            ability = "INDESTRUCTIBLE" if counter else "FIRST_STRIKE"
            assert (unit["power"],unit["toughness"]) == (2,1+counter) and ability in unit["keywords"]
            main(t,turn+2)
            unit = permanent(t.own,helper)
            assert ability not in unit["keywords"] and unit["power"]==unit["toughness"]==1+counter


def check_pair(name, spec, colors):
    from pipeline_smoke import pay
    mode=spec["target"]
    helper="Memnite"
    cost="".join(c[0] for c in colors)
    for skip in ([True,False] if mode=="OptionalFight" else [False]):
        with table({name:12, helper:4, "Mana Confluence":44},1,life=40,opponent={helper:60}) as t:
            for i in range(len(cost)):
                turn=1+2*i
                main(t,turn)
                t.use("hand","Mana Confluence")
                if not i:
                    t.forward(lambda:t.seat==2 and t.view["phase"]=="MAIN1" and t.view["turn"]==2)
                    card=t.frame["views"][1]["players"][1]["hand"][0]
                    t.choose("card:"+str(card["id"]))
            t.use("hand",helper)
            main(t,turn)
            pay(t,cost)
            before=t.own
            us="card:"+str(permanent(t.own,helper)["id"])
            them="card:"+str(permanent(t.opp,helper)["id"])
            for cancel in [True,False]:
                cast(t,name,spec)
                assert t.request["kind"]=="InputSelectTargets" and t.request["minCount"]==1
                assert set(t.options)=={us,"cancel"} and "由你操控" in t.request["message"]
                t.choose(them,reject=True)
                t.choose(us)
                assert t.request["kind"]=="InputSelectTargets" and "不由你操控" in t.request["message"]
                assert set(t.options)=={them,"cancel"} | ({"ok"} if mode=="OptionalFight" else set())
                assert t.request["minCount"]==int(mode!="OptionalFight")
                t.choose(us,reject=True)
                if cancel:
                    t.choose("cancel")
                    assert before==t.own and not t.view["stackItems"]
            t.choose("ok" if skip else them)
            for v in t.frame["views"]:
                item,=v["stackItems"]
                assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
                assert len(item["targets"])==2-int(skip)
            main(t,turn)
            assert name in t.own["graveyard"]
            assert any("card:"+str(c["id"])==them for c in t.opp["battlefield"])==skip
            if mode=="Fight":
                assert helper in t.own["graveyard"]
            else:
                body=permanent(t.own,helper)
                assert body["power"]==body["toughness"]==(3 if mode=="OptionalFight" else 1)
                main(t,turn+2)
                assert permanent(t.own,helper)["power"]==1


def front(name,spec,colors):
    if spec["target"] in ("Fight","OptionalFight","Bite"):
        return check_pair(name,spec,colors)
    if name not in ("Umara Wizard","Boggart Trawler","Hagra Mauling","Kabira Takedown","Spikefield Hazard"):
        return check_extended(name,spec,colors)
    from pipeline_smoke import pay
    wizard=name=="Umara Wizard"
    helper="Fugitive Wizard" if wizard else "Memnite"
    with table({name:12,helper:4,"Mana Confluence":44},1,life=40) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        if wizard:
            pay(t,colors)
            cast(t,name,spec)
            main(t,turn)
            main(t,turn+2)
            pay(t,"U")
            t.use("hand",helper)
            t.forward(lambda:any(x["kind"]=="trigger" for x in t.view["stackItems"]))
            assert any(x["description"]==spec["trigger"] for x in t.view["stackItems"])
            main(t,turn+2)
            assert "FLYING" in permanent(t.own,name)["keywords"]
            main(t,turn+4)
            assert "FLYING" not in permanent(t.own,name)["keywords"]
            return
        if name=="Boggart Trawler":
            # The opponent has discarded to hand size in cleanup.
            assert t.opp["graveyardCards"]
            count=len(t.opp["graveyardCards"])
            pay(t,colors)
            cast(t,name,spec)
            t.forward(lambda:t.request["kind"]=="InputSelectTargets")
            assert t.request["message"]==spec["trigger"]
            assert set(t.options)=={"player:1","player:2"}
            t.choose("player:2")
            main(t,turn)
            assert not t.opp["graveyardCards"] and t.opp["exileCount"]==count
            return
        t.use("hand",helper)
        main(t,turn)
        target=permanent(t.own,helper)
        pay(t,colors)
        cast(t,name,spec)
        assert t.request["kind"]=="InputSelectTargets"
        assert t.request["message"]==spec["trigger"]
        assert ("player:2" in t.options)==(name=="Spikefield Hazard")
        t.choose("card:"+str(target["id"]))
        for v in t.frame["views"]:
            item,=v["stackItems"]
            assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name]
        main(t,turn)
        assert not any(x["id"]==target["id"] for x in t.own["battlefield"])
        if name=="Spikefield Hazard":
            assert t.own["exileCards"][0]["name"]==helper
        else:
            assert helper in t.own["graveyard"]
        assert name in t.own["graveyard"]
