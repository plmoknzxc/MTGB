"""Play every print through the actual game protocol."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from evasion_smoke import play_other


def suspend(name,spec,colors):
    from pipeline_smoke import pay
    count=spec["ops"][0][1]
    price=[s if s!="1" else "G" for s in spec["cost"].split()]
    for accept in (None,False,True):
        with table({name:12,"Mana Confluence":48},1,life=40) as t:
            spend=colors if accept is None else price
            for i in range(len(spend)):
                turn=1+2*i
                main(t,turn)
                t.use("hand","Mana Confluence")
            pay(t,spend)
            t.use("hand",name)
            assert t.request["kind"]=="dialog" and "延缓" in t.options["choice:"+str(int(accept is None))]
            t.choose("cancel")
            assert not t.own["exileCards"]
            t.use("hand",name)
            t.choose("choice:0")
            if accept is None:
                assert t.view["stackItems"][0]["castFrom"]=="Hand"
                main(t,turn)
                assert permanent(t.own,name)["summoningSick"]
                continue
            assert not t.view["stackCount"]
            for left in range(count,0,-1):
                for view in t.frame["views"]:
                    ex,=view["players"][0]["exileCards"]
                    assert ex["printingKey"]==KEYS[name] and ex["counters"][0]["count"]==left
                t.forward(lambda:t.view["stackCount"]>0)
                assert t.view["turn"]==turn+2*(count-left+1)
                for view in t.frame["views"]:
                    item,=view["stackItems"]
                    assert item["source"]["zone"]=="Exile" and item["description"]==spec["trigger"]
                t.forward(lambda:not t.view["stackCount"] or "你可以施放" in t.view["stackItems"][0]["description"])
            assert "你可以施放" in t.view["stackItems"][0]["description"]
            t.forward(lambda:t.request["kind"]=="InputConfirm")
            assert t.seat==1 and "延缓" in t.request["message"]
            t.choose("yes" if accept else "no")
            if accept:
                assert t.view["stackItems"][0]["castFrom"]=="Exile"
                main(t,turn+2*count)
                assert not permanent(t.own,name)["summoningSick"] and not t.own["exileCards"]
            else:
                main(t,turn+2*count+2)
                ex,=t.own["exileCards"]
                assert not ex.get("counters") and ex["printingKey"]==KEYS[name]


def landcycle(name,actions):
    from search_smoke import candidates
    nouns={"Basic":"基本地","Island":"海岛","Swamp":"沼泽","Plains":"平原","Forest":"树林","Mountain":"山脉"}
    for index,(typ,cost) in enumerate(actions):
        land=typ if typ!="Basic" else "Forest"
        for take in (False,True):
            with table({name:15,land:35,"Mana Confluence":10},1) as t:
                t.use("hand",land)
                main(t,3)
                t.use("hand",land)
                before=t.own
                t.use("hand",name)
                choices=[o for o in t.request["options"] if o.get("faceKind")=="activation"]
                assert len(choices)==len(actions)
                choice=choices[index]
                assert choice["label"].startswith(nouns[typ]+"循环") and "".join("{"+s+"}" for s in cost.split()) in choice["label"]
                t.choose("cancel")
                assert t.own==before
                t.use("hand",name)
                t.choose(choice["id"])
                assert t.own["graveyard"]==[name] and all(c["tapped"] for c in t.own["battlefield"])
                for v in t.frame["views"]:
                    item,=v["stackItems"]
                    assert item["source"]["printingKey"]==KEYS[name] and item["source"]["zone"]=="Hand"
                    assert nouns[typ] in item["description"],item["description"]
                t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
                picks=candidates(t)
                assert {o["card"]["name"] for o in picks}=={land}
                if take:
                    t.choose(picks[0]["id"])
                t.choose("ok")
                if take:
                    assert t.seat==2 and t.request["kind"]=="RevealCards"
                    shown,=t.request["previewCards"]
                    assert shown["name"]==land and shown in t.own["hand"] and shown not in before["hand"]
                    t.choose("confirm-cards")
                assert t.own["libraryCount"]==before["libraryCount"]-int(take)
                assert len(t.own["hand"])==len(before["hand"])-1+int(take)

def zone_change(name,spec,check_copy=None):
    from pipeline_smoke import pay
    from batch76_smoke import fuel_symbols
    kind=spec["lifecycle"]
    cost=fuel_symbols(spec["cost"])
    cycle=spec["handCycle"]
    if cycle and cycle[0][0]=="Plains":
        landcycle(name,cycle)
    if cycle:
        # Follow the discarded card, without discarding a second copy.
        land="Plains"
        with table({name:12,land:48},1) as t:
            for i in range(len(cost)):
                turn=2*i+1
                main(t,turn)
                t.use("hand",land)
                if turn==3:
                    t.use("hand",name)
                    assert "循环" in t.options["choice:0"]
                    t.choose("choice:0")
                    item,=t.view["stackItems"]
                    assert item["source"]["zone"]=="Hand"
                    if cycle[0][0]=="Draw":
                        assert item["description"]=="抓一张牌。"
                    else:
                        assert "平原" in item["description"]
                        t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
                        t.choose("ok")
            assert t.own["graveyard"]==[name]
            t.use("graveyardCards",name)
            item,=t.view["stackItems"]
            assert item["description"]==spec["trigger"] and item["source"]["zone"]=="Graveyard"
            main(t,turn)
            assert permanent(t.own,name)["token"] and t.own["exileCards"][0]["printingKey"]==KEYS[name]
    modes=("short","decline","accept") if kind=="Madness" else ("copy",)
    for mode in modes:
        with table({name:12,"Merfolk Looter":12,"Mana Confluence":36},1,life=60) as t:
            for i in range(max(3,len(cost))):
                turn=1+2*i
                main(t,turn)
                t.use("hand","Mana Confluence")
                if turn==3:
                    pay(t,"UU")
                    t.use("hand","Merfolk Looter")
            src=next(c for c in t.own["hand"] if c["name"]==name)
            if mode=="short":
                pay(t,"W"*3)
            t.use("battlefield","Merfolk Looter")
            t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
            t.choose("card:"+str(src["id"]))
            t.choose("ok")
            if kind=="Madness":
                for v in t.frame["views"]:
                    item,=v["stackItems"]
                    assert item["kind"]=="trigger" and item["description"]==spec["trigger"]
                    assert item["source"]["zone"]=="Exile" and item["source"]["printingKey"]==KEYS[name]
                    assert v["players"][0]["exileCards"][0]["printingKey"]==KEYS[name]
                t.forward(lambda:not t.view["stackCount"])
                if mode=="short":
                    assert "yes" not in t.options
                    if t.request["kind"]=="InputConfirm":
                        t.choose("no")
                else:
                    assert t.seat==1 and t.request["kind"]=="InputConfirm" and "疯魔" in t.request["message"]
                    assert set(t.options)=={"yes","no"}
                    t.choose("yes" if mode=="accept" else "no")
                assert not t.own["exileCards"]
                if mode=="accept":
                    for v in t.frame["views"]:
                        spell,=v["stackItems"]
                        assert spell["castFrom"]=="Exile" and spell["source"]["printingKey"]==KEYS[name]
                    assert sum(c["tapped"] for c in t.own["battlefield"] if c["land"])==len(cost)
                    main(t,turn)
                    assert not permanent(t.own,name).get("token") and not t.own["graveyardCards"]
                else:
                    assert t.own["graveyard"]==[name] and not t.view["stackCount"]
                    if mode=="decline":
                        assert not any(c["tapped"] for c in t.own["battlefield"] if c["land"])
                continue
            assert t.own["graveyard"]==[name]
            dead=t.use("graveyardCards",name)
            assert not t.own["graveyardCards"] and t.own["exileCards"][0]["printingKey"]==KEYS[name]
            assert sum(c["tapped"] for c in t.own["battlefield"] if c["land"])==len(cost)
            for v in t.frame["views"]:
                item,=v["stackItems"]
                assert item["kind"]=="ability" and item["description"]==spec["trigger"],item["description"]
                assert item["source"]["zone"]=="Graveyard" and item["source"]["id"]==dead["id"]
            t.choose("card:"+str(dead["id"]),reject=True)
            main(t,turn)
            eternal=kind=="Eternalize"
            for v in t.frame["views"]:
                token=permanent(v["players"][0],name)
                assert token["token"] and token["tokenSourcePrintingKey"]==KEYS[name]
                assert token["currentColors"]==(4 if eternal else 1) and not token["manaCost"]
                assert set(token["currentType"].split())==set(src["currentType"].split())|{"Zombie"}
                assert token["summoningSick"] and token["keywords"]==src["keywords"]
                assert (token["power"],token["toughness"])==((4,4) if eternal else (src["power"],src["toughness"]))

            if check_copy:
                check_copy(t,name,turn)

def check(name, spec, colors):
    from pipeline_smoke import pay
    kind = spec["lifecycle"]
    if kind in ("Embalm","Eternalize","Madness"):
        zone_change(name,spec)
    if spec.get("landcycle"):
        landcycle(name,spec["landcycle"])
    if kind=="Suspend":
        return suspend(name,spec,colors)
    for mode in range(2 if kind in ("Ward","Dash") else 1):
        opp = {"Island":30,"Unsummon":30} if kind=="Ward" else {"Memnite":60}
        with table({name:12,"Memnite":12,"Mana Confluence":36},1,life=40,opponent=opp) as t:
            lands=max(len(colors),4 if kind=="Ward" else 3 if kind=="Dash" else 1)
            for i in range(lands):
                turn=1+2*i
                main(t,turn)
                t.use("hand","Mana Confluence")
                if not i and kind in ("Mentor","Banding"):
                    for _ in range(2 if kind=="Mentor" else 1):
                        if not any(c["name"]=="Memnite" for c in t.own["hand"]):
                            break
                        t.use("hand","Memnite")
                        main(t,turn)
                if kind=="Ward":
                    t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
                    play_other(t,"Island")
                if not i and kind=="Banding":
                    t.forward(lambda:t.seat==2 and t.view["turn"]==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
                    play_other(t,"Memnite")
            if kind in ("Ward","Banding"):
                turn+=2
                main(t,turn)
            pay(t,colors+["G"]*(lands-len(colors)))
            t.use("hand",name)
            if spec.get("landcycle") or spec.get("handCycle"):
                assert t.request["options"][0]["castingFace"]["printingKey"]==KEYS[name]
                t.choose("choice:0")
            if kind=="Dash":
                assert "掩袭" in t.options["choice:1"]
                t.choose("cancel")
                t.use("hand",name)
                t.choose("choice:"+str(mode))
            assert t.view["stackItems"][0]["source"]["printingKey"]==KEYS[name]
            main(t,turn)
            host=permanent(t.own,name)
            assert host["printingKey"]==KEYS[name]
            if kind in ("Landcycle","Embalm","Eternalize","Madness"):
                assert not host.get("token") and not t.own["exileCards"]
                return
            if kind!="Ingest":
                assert kind.upper() in host["keywords"]
            def stack():
                t.forward(lambda:t.view["stackCount"]>0)
                for v in t.frame["views"]:
                    item=v["stackItems"][0]
                    assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name],item["description"]
            if kind=="Ward":
                t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,"Unsummon")
                t.choose("card:"+str(host["id"]))
                stack()
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                assert "守护" in t.request["message"] and t.seat==2
                t.choose("yes" if mode else "no")
                t.forward(lambda:not t.view["stackCount"])
                assert any(c["id"]==host["id"] for c in t.own["battlefield"])==bool(not mode)
            elif kind=="Dash":
                assert host["summoningSick"]==bool(not mode)
                if mode:
                    stack()
                t.forward(lambda:t.view["turn"]==turn+1)
                assert any(c["id"]==host["id"] for c in t.own["battlefield"])==bool(not mode)
            elif kind=="Phasing":
                main(t,turn+2)
                assert not any(c["id"]==host["id"] for c in t.own["battlefield"])
                main(t,turn+4)
                assert permanent(t.own,name)["id"]==host["id"]
            elif kind in ("Fading","Vanishing"):
                n=int(spec["cost"])
                assert host["counters"][0]["count"]==n
                for i in range(1,n+1+(kind=="Fading")):
                    stack()
                    main(t,turn+2*i)
                    if i==n+(kind=="Fading"):
                        assert any(c["name"]==name for c in t.own["graveyardCards"])
                    else:
                        current=permanent(t.own,name)
                        assert sum(c["count"] for c in current.get("counters",[]))==n-i
            elif kind=="Outlast":
                t.choose("card:"+str(host["id"]),reject=True)
                main(t,turn+2)
                if len(colors)==1:
                    t.use("hand","Mana Confluence")
                pay(t,"G"+spec["cost"][-1])
                t.use("battlefield",name)
                stack()
                main(t,turn+2)
                card=permanent(t.own,name)
                assert card["tapped"] and card["power"]==host["power"]+1
            elif kind=="Banding":
                band(t,name,host,turn)
            else:
                if kind in ("Devoid","Ingest"):
                    assert host["currentColors"]==0
                main(t,turn+2)
                t.forward(lambda:t.request["kind"]=="InputAttack")
                t.choose("attack-all")
                t.choose("ok")
                if kind=="Mentor" and t.request["kind"]=="InputSelectTargets":
                    t.use("battlefield","Memnite")
                if kind in ("Mentor","Myriad","Ingest"):
                    stack()
                t.forward(lambda:t.view["phase"]=="MAIN2")
                if kind=="Mentor":
                    assert any(c["name"]=="Memnite" and c["power"]==2 for c in t.own["battlefield"])
                if kind=="Ingest":
                    assert t.opp["exileCount"]==1
                if kind=="Myriad":
                    assert not any(c.get("token") for c in t.own["battlefield"])

def band(t,name,host,turn):
    wall="Defender" in host["keywords"] or "DEFENDER" in host["keywords"]
    mate=permanent(t.own,"Memnite")["id"]
    enemy=permanent(t.opp,"Memnite")["id"]
    if wall:
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
    else:
        main(t,turn+2)
        t.forward(lambda:t.request["kind"]=="InputAttack")
    t.choose("attack-all")
    t.choose("ok")
    if not wall:
        assert t.request["kind"]=="InputSelectCardsFromList" and "结合" in t.request["message"]
        t.choose("card:"+str(mate))
        t.choose("ok")
    t.forward(lambda:t.request["kind"]=="InputBlock")
    if wall:
        t.choose(f"block:{host['id']}:{enemy}")
        t.choose(f"block:{mate}:{enemy}")
    else:
        t.choose(f"block:{enemy}:{mate}")
    t.choose("ok")
    t.forward(lambda:t.request["kind"]=="AssignAmount" or t.view["phase"]=="MAIN2")
    if "TRAMPLE" in host["keywords"]:
        assert t.request["kind"]=="AssignAmount" and t.request["sourceCard"]["id"]==host["id"]
        assert any(row["targetKind"]=="player" for row in t.request["allocations"])
        t.choose("confirm-amount")
        t.forward(lambda:t.request["kind"]=="AssignAmount" or t.view["phase"]=="MAIN2")
    if t.request["kind"]=="AssignAmount":
        assert t.seat==1 and {a["targetId"] for a in t.request["allocations"]}=={mate,host["id"]}
        t.choose("confirm-amount")
    else:
        assert "FIRST_STRIKE" in host["keywords"]
    t.forward(lambda:t.view["phase"]=="MAIN2")
