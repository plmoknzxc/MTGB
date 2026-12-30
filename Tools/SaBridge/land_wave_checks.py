"""Production worker replays for spell fronts, Channel and conditional mana."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from spell_land_checks import cast


def key(c):
    return "card:"+str(c["id"])


def attack(t):
    t.forward(lambda:t.seat==1 and t.request["kind"]=="InputAttack")
    t.choose(f"attack:{permanent(t.own,'Memnite')['id']}:player:2")
    t.choose("ok")
    t.forward(lambda:t.seat==1 and t.request["kind"]=="InputPassPriority")


def channel(n,k):
    from pipeline_smoke import pay
    color={"Eiganjo":"W","Endures":"G","Otawara":"U","Takenuma":"B","Sokenzan":"R"}[k]
    cost="G"*({"Eiganjo":2,"Endures":1}.get(k,3))+color
    with table({n:60},2) as t:
        t.use("hand",n)
        assert permanent(t.own,n)["printingKey"]==KEYS[n]
        t.use("battlefield",n)
        assert t.own["manaPool"]==[int(x==color) for x in "WUBRGC"]
    with table({n:12,"Memnite":4,"Mana Confluence":44},1,life=40,opponent={"Memnite":60}) as t:
        for i in range(len(cost)):
            turn=1+i*2
            main(t,turn)
            t.use("hand","Mana Confluence")
            if i==0:
                t.use("hand","Memnite")
                main(t,turn)
                t.forward(lambda:t.seat==2 and t.view["phase"]=="MAIN1" and t.view["turn"]==2)
                t.choose(key(t.frame["views"][1]["players"][1]["hand"][0]))
        if k=="Eiganjo":
            attack(t)
        pay(t,cost)
        before=t.own
        t.use("hand",n)
        assert "魂力" in t.options["choice:1"]
        t.choose("cancel")
        assert before==t.own
        t.use("hand",n)
        t.choose("choice:1")
        if k in ("Endures","Eiganjo","Otawara"):
            assert t.request["kind"]=="InputSelectTargets"
            t.choose(key(permanent(t.own if k=="Eiganjo" else t.opp,"Memnite")))
        assert any(c["name"]==n for c in t.own["graveyardCards"])
        assert "魂力" in t.view["stackItems"][0]["description"]
        t.forward(lambda:t.request["kind"]!="InputPassPriority" or not t.view["stackCount"])
        if t.request["kind"]=="InputConfirm":
            t.choose("no")
        if k=="Takenuma" and t.request["kind"]=="InputSelectCardsFromList":
            assert "ok" not in t.options
            t.choose(next(iter(t.options)))
            t.choose("ok")
        t.forward(lambda:t.seat==1 and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
        if k=="Sokenzan":
            assert len(t.own["battlefield"])==len(cost)+3
        elif k=="Takenuma":
            assert len(t.own["graveyardCards"]) in (3,4)
        else:
            assert not any(c["name"]=="Memnite" for c in (t.own if k=="Eiganjo" else t.opp)["battlefield"])


def front(n,c,colors):
    from pipeline_smoke import pay
    k=c["target"]
    cost="".join("G" if x=="X" else x[0] for x in colors)
    with table({n:12,"Memnite":4,"Mana Confluence":44},1,life=40,opponent={"Divination":60}) as t:
        for i in range(len(cost)):
            turn=1+i*2
            main(t,turn)
            t.use("hand","Mana Confluence")
        t.use("hand","Memnite")
        main(t,turn)
        ally=key(permanent(t.own,"Memnite"))
        pay(t,cost)
        if k in ("AwakenX","Smashing"):
            t.use("hand",n)
            assert list(t.options)==["choice:0","choice:1","cancel"]
            t.choose("choice:1")
            if k=="Smashing":
                t.choose(ally)
            t.choose("ok")
        else:
            cast(t,n,c)
        if k in ("Insight","Predation","Fury","Ray"):
            t.choose("player:1" if k=="Ray" else "player:2")
        elif k=="Shelter":
            t.choose(ally)
        elif k=="Eruption":
            t.choose(key(t.own["battlefield"][0]))
        if k=="Fury":
            assert t.request["kind"]=="InputSelectCardsFromList"
            t.choose(ally)
            t.choose("ok")
        assert t.view["stackCount"]>0
        t.forward(lambda:t.request["kind"]!="InputPassPriority" or not t.view["stackCount"])
        if k in ("Freyalise","Eruption"):
            t.choose("yes" if k=="Freyalise" else "no")
        elif k=="Shelter":
            assert len(t.options)==5
            t.choose("choice:0")
        elif k in ("Predation","Vision","Symbiosis","Teachings","Valakut","Mimic"):
            options=[o for o in t.request["options"] if o["id"].startswith("card:")]
            assert options and all(o["card"]["name"] for o in options)
            if k=="Predation":
                assert all(o["card"]["name"]=="Divination" for o in options)
            t.choose(options[0]["id"])
            t.choose("ok")
        main(t,turn)
        if k=="Ray":
            assert permanent(t.own,"Memnite")["tapped"]
        if k in ("Smashing","Fury","Freyalise"):
            assert not any(x["name"]=="Memnite" for x in t.own["battlefield"])
        if k=="Predation":
            assert t.opp["graveyardCards"][0]["name"]=="Divination"


def special(n,k):
    if k == "Tower":
        from commander_smoke import check_tower
        check_tower(KEYS[n])
    for seat in (1,2):
        with table({n:60},seat,life=40) as t:
            t.use("hand",n)
            card=permanent(t.own,n)
            assert card["land"] and card["printingKey"]==KEYS[n]
            assert card["tapped"]==(k in ("Shelters","Bandit","Primal","Arena"))
            if k in ("Pool","Crater","Orchard","Arbor","Tower"):
                assert key(card) not in t.options
            if k in ("Pool","Crater","Orchard","Tower"):
                continue
            main(t,3)
            before=t.own
            t.use("battlefield",n)
            if k in ("Primal","Headquarters"):
                t.color("G")
            assert sum(t.own["manaPool"])==1
            assert before["life"]-t.own["life"]=={"Bandit":3,"Shelters":2}.get(k,0)
            t.choose("undo-mana")
            assert before==t.own
