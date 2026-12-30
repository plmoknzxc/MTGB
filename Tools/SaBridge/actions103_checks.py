"""Cross-seat checks for extra costs, assists and activations from hand."""
from equipment_smoke import key
from land_smoke import table,KEYS
from static_smoke import main,permanent
from alternatives101_checks import mana

def check(name,spec,colors):
    from pipeline_smoke import pay
    target=spec['target']
    if target in ("Transmute","ArtifactCycle","Transfigure"):
        return search(name,spec,colors)
    helper="Memnite"
    land="Mana Confluence"
    special=target in ("Ninjutsu","Reinforce","Kicker","Ritual")
    deck={name:12,helper:19,land:29} if special else {name:12,land:48}
    ninja=target=="Ninjutsu"
    reinforce=target=="Reinforce"
    with table(deck,1,life=80) as t:
        spend=mana(spec['cost']) if ninja or reinforce else colors
        turn=1
        if special:
            for _ in range(2):
                t.use("hand",helper)
                main(t,1)
            first,second=[z for z in t.own["battlefield"] if z["name"]==helper]
        for i in range(len(spend)):
            turn=i*2+1
            main(t,turn)
            t.use("hand",land)
            if i==0 and target=="Assist":
                t.forward(lambda:t.view["turn"]==2 and t.view["phase"]=="MAIN1" and t.seat==2)
                t.choose(key(t.frame["views"][1]["players"][1]["hand"][0]))
        if ninja:
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputAttack")
            for z in (first,second):t.choose(f"attack:{z['id']}:player:2")
            t.choose('ok')
            t.forward(lambda:t.seat==1 and t.view["phase"]=="COMBAT_DECLARE_BLOCKERS" and t.request["kind"]=="InputPassPriority")
        if target!='Assist':pay(t,spend)
        if special:
            def start():
                card=t.use("hand",name)
                assert card['printingKey']==KEYS[name]
                if target!='Ritual':
                    label={"Ninjutsu":"忍术","Reinforce":"补强","Kicker":"增幅"}[target]
                    t.choose(next(k for k,v in t.options.items() if v.startswith(label)))
                assert key(first) in t.options and key(second) in t.options
            start()
            t.choose("cancel")
            assert not t.view["stackCount"] and len([z for z in t.own["battlefield"] if z["name"]==helper])==2
            start()
            t.choose(key(second))
            if not reinforce:t.choose("ok")
            for v in t.frame["views"]:
                s=v["stackItems"][0]
                assert s["source"]["printingKey"]==KEYS[name]
                if ninja or reinforce:
                    assert s["description"]==spec.get("triggerTexts",{}).get("NINJUTSU",spec["trigger"])
            if not reinforce:assert [z["id"] for z in t.own["battlefield"] if z["name"]==helper]==[first["id"]]
            if ninja:
                if spec["event"]=="pairs168":
                    from pairs167_checks import drive
                    drive(t,lambda:not t.view["stackCount"] and t.request["kind"]=="InputPassPriority",[key(first)])
                else:
                    t.forward(lambda:not t.view["stackCount"])
                c=permanent(t.own,name)
                assert c["attacking"] and c["tapped"]
                main(t,turn+2)
                assert t.opp["life"]==79-c["power"]*(2 if "Double Strike" in spec["keys"] else 1)
                return
        else:
            t.use("hand",name)
            if target=="Assist":
                t.choose(next(k for k,v in t.options.items() if v.startswith("协力")))
                assert t.seat==2 and set(t.options)=={"choice:0","choice:1"}
                t.choose("choice:1")
        main(t,turn)
        if reinforce:
            assert next(z for z in t.own["battlefield"] if z["id"]==second["id"])["power"]==(3 if "Reinforce:2:" in " ".join(spec["keys"]) else 2)
            assert any(z["name"]==name for z in t.own['graveyardCards'])
            if any(k.startswith("Scavenge:") for k in spec["keys"]):
                for _ in range(5):
                    turn+=2
                    main(t,turn)
                    t.use('hand',land)
                pay(t,'GGGGGGG')
                t.use("graveyardCards",name)
                assert "食腐" in t.request["message"]
                t.choose(key(second))
                for v in t.frame["views"]:
                    item=v["stackItems"][0]
                    assert "食腐" in item["description"],item["description"]
                main(t,turn)
                assert not t.own["graveyardCards"]
                assert next(z for z in t.own["battlefield"] if z["id"]==second["id"])["power"]==7
        elif target=="Ritual":assert t.own["manaPool"]==[0,0,4,0,0,0]
        elif target=="Restricted":assert t.own["manaPool"]==[0,0,0,7,0,0]
        elif target=="Kicker":assert permanent(t.own,name)["power"]==2
        else:
            assert permanent(t.own,name)["printingKey"]==KEYS[name]
            assert t.opp["battlefield"][0]["tapped"]

def search(name,spec,colors):
    from pipeline_smoke import pay
    from cycling_smoke import candidates
    mode=spec["target"]
    trans=mode=="Transfigure"
    artifact=mode=="ArtifactCycle"
    goal="Hill Giant" if trans else "Great Furnace" if artifact else "Wind Drake"
    land="Mana Confluence"
    with table({name:12,goal:12,land:36},1,life=80) as t:
        spend=colors if trans else mana(spec['cost'])
        for i in range(len(spend)):
            turn=1+2*i
            main(t,turn)
            t.use("hand",land)
        pay(t,spend)
        t.use("hand",name)
        if trans:
            main(t,turn+2)
            pay(t,"GBB")
            t.use("battlefield",name)
        else:
            label="神器地循环" if artifact else "易质"
            t.choose(next(k for k,v in t.options.items() if v.startswith(label)))
        assert t.own["graveyard"]==[name]
        t.forward(lambda:t.request['kind']=='InputSelectCardsFromList')
        opts=candidates(t)
        assert {o["card"]["name"] for o in opts}==({goal} if artifact else {goal,name})
        t.choose(next(o["id"] for o in opts if o["card"]["name"]==goal))
        t.choose("ok")
        if trans:assert permanent(t.own,goal)["printingKey"]==KEYS[goal]
        else:
            assert t.seat==2 and t.request["kind"]=="RevealCards"
            assert t.request["previewCards"][0]["name"]==goal
            t.choose("confirm-cards")
