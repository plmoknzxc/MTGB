"""Dual-seat verification of combined triggers, graveyard and mana choices."""
from equipment_smoke import key
from land_smoke import table, KEYS
from static_smoke import main,permanent
LAND="Mana Confluence"

def ward(name):
    for accept in (False,True):
        with table({name:12,"Mountain":48},1,opponent={"Island":36,"Unsummon":24}) as t:
            main(t,1)
            t.use('hand',"Mountain")
            main(t,3)
            t.use('hand',"Mountain")
            t.use("hand",name)
            main(t,3)
            creature=permanent(t.own,name)
            def oppmain():
                t.forward(lambda:t.view["turn"]==4 and t.seat==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
            def play(n):
                t.choose(key(next(c for c in t.frame["views"][1]["players"][1]["hand"] if c["name"]==n)))
            oppmain()
            play("Island")
            oppmain()
            play("Unsummon")
            t.choose(key(creature))
            assert "守护" in t.view["stackItems"][0]["description"], t.view["stackItems"][0]["description"]
            t.forward(lambda:"yes" in t.options)
            assert '2点生命' in t.request['message'] and t.seat==2
            t.choose("yes" if accept else "no")
            oppmain()
            assert any(z['name']==name for z in t.own["battlefield"])!=accept
            assert t.opp["life"]==(18 if accept else 20)

def check(name,spec,colors):
    from pipeline_smoke import pay
    target=spec["target"]
    if target=="Ward":return ward(name)
    if target=="Reinforce":
        from actions103_checks import check
        return check(name,spec,colors)
    if target=="Morph":
        from alternatives101_checks import check
        check(name,spec,colors)
    forest=target=="Lumber"
    helper="Forest" if forest else "Memnite"
    deck={name:12,LAND:30,helper:18} if target in ("Lumber","Mentor") else {name:18,LAND:42}
    with table(deck,1,life=80) as t:
        main(t,1)
        if target=="Mentor":
            t.use("hand",helper)
            main(t,1)
        turn=1
        for n in range(len(colors)):
            turn=2*n+1
            main(t,turn)
            t.use("hand",LAND)
        pay(t,colors)
        t.use("hand",name)
        main(t,turn)
        c=permanent(t.own,name)
        assert c["printingKey"]==KEYS[name]
        if target=="Identity":
            main(t,turn+2)
            assert key(c) not in t.options
            return
        if target=="SingleDamage":
            assert c["power"]==c["toughness"]==4
            return
        turn+=2
        main(t,turn)
        if target in ("Mentor","Untap","Dethrone"):
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputAttack")
            t.choose(f"attack:{c['id']}:player:2")
            if target=="Mentor":
                ally=permanent(t.own,helper)
                t.choose(f"attack:{ally['id']}:player:2")
            t.choose("ok")
            t.forward(lambda:t.view["phase"]=="MAIN2" and not t.view["stackCount"] and t.seat==1)
            if target=="Mentor":
                assert permanent(t.own,helper)["power"]==2
                return
            if target=="Dethrone":assert permanent(t.own,name)["power"]==3
            else:pay(t,'GG')
        if forest:
            assert key(c) not in t.options
            for i in range(2):
                if i:
                    turn+=2
                    main(t,turn)
                t.use("hand","Forest")
        if target=="Morph":
            assert key(c) not in t.options
            pay(t,"G")
            t.use("hand",name)
            main(t,turn)
        before=t.own
        t.choose(key(c))
        label=spec['triggerTexts']['0']
        choices={k:v for k,v in t.options.items() if v.startswith(label)}
        assert len(choices)==(4 if forest else 1 if target=="Dethrone" else 5),t.options
        t.choose("cancel")
        for k,label in choices.items():
            t.choose(key(c))
            t.choose(k)
            if t.request["kind"]=="InputSelectCardsFromList":
                t.choose("cancel")
                assert before==t.own
                t.choose(key(c))
                t.choose(k)
                for z in reversed(before["battlefield"]):
                    if key(z) in t.options and 'ok' not in t.options:t.choose(key(z))
                t.choose("ok")
            assert t.own["manaPool"]==[label.split("：")[-1].count("{"+x+"}") for x in "WUBRGC"],(t.own['manaPool'],label)
            if forest:assert t.own["graveyardCards"][-1]["name"]=="Forest"
            if target=="Untap":assert not permanent(t.own,name)["tapped"]
            if target=="Dethrone":assert t.own["life"]==before["life"]-3
            t.choose("undo-mana")
            assert before==t.own
