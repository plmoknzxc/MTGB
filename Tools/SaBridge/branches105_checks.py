"""Check public choices from both seats, including the controller of assigned damage."""
from equipment_smoke import key
from land_smoke import table,KEYS
from static_smoke import main,permanent
from evasion_smoke import play_other,second
from pipeline_smoke import pay

LAND="Mana Confluence"
def attack(t,c):
    t.forward(lambda:t.request['kind']=='InputAttack')
    t.choose(f"attack:{c['id']}:player:2")
    t.choose("ok")

def check_ferocious(t,name,turn):
    token=permanent(t.own,name)
    assert "card:"+str(token["id"]) not in t.options
    main(t,turn+2)
    before=t.own
    for count in [0,1,4]:
        t.use("battlefield",name)
        assert t.request["message"]=="getAbilityToPlay"
        assert {v.count("{G}") for k,v in t.options.items() if k!="cancel"}=={1,4}
        if count:
            t.choose(next(k for k,v in t.options.items() if v.count("{G}")==count))
            assert t.own["manaPool"]==[0,0,0,0,count,0] and permanent(t.own,name)["tapped"]
            t.choose("undo-mana")
        else:
            t.choose("cancel")
        assert t.own==before

def check(name,spec,colors):
    target=spec['target']
    if target=="Specialize":
        from specialize_checks import check as specialize
        return specialize(name,spec)
    if target=="Fogey":
        from fogey_checks import check as fogey
        return fogey(name,spec)
    if target in ("Companion","NamedPartner"):
        from partners109_checks import check as partners
        return partners(name,spec,colors)
    if target in ("Ripple","Powder","MiracleSquad","Splice","DeckZero","SearchCast","Behold","EitherWard"):
        from mixed108_checks import check as mixed
        return mixed(name,spec,colors)
    if target in ("Evidence","DiscardWard"):
        from ward106_checks import check as check_ward
        return check_ward(name,spec,colors)
    if target in ("Squad","GraveSquad"):
        from squad106_checks import check as squad
        return squad(name,spec,colors)
    if target=="Eternalize":
        from lifecycle_checks import zone_change
        return zone_change(name,spec,check_copy=check_ferocious)
    if target in ("LandEscape","CascadeEscape"):
        from escape107_checks import check as escape
        return escape(name,spec,colors)
    if target=='ExtraMana':
        with table({name:7,LAND:46,"Memnite":7},1,life=70) as t:
            for turn in range(1,16,2):
                main(t,turn)
                t.use("hand",LAND)
            pay(t,colors)
            t.use('hand',name)
            main(t,17)
            pay(t,"GGG")
            card=t.use('hand','Memnite')
            assert '盟会韵集' in t.request['message'] and 'choice:3' in t.options
            t.choose("cancel")
            assert any(c['id']==card['id'] for c in t.own['hand'])
            t.use('hand','Memnite')
            t.choose("choice:3")
            main(t,17)
            body=permanent(t.own,'Memnite')
            assert body['power']==4 and body['toughness']==4
        return
    if target=='Soulshift':
        from death_checks import check_trigger
        return check_trigger(name,spec,colors)
    if target=='Assign':
        with table({"Mountain":30,"Goblin Trailblazer":30},1,opponent={name:15,"Plains":24,"Memnite":21}) as t:
            t.use("hand","Mountain")
            second(t)
            for n in ["Plains",name,"Memnite","Memnite"]:
                play_other(t,n)
                second(t)
            main(t,3)
            t.use("hand","Mountain")
            t.use("hand","Goblin Trailblazer")
            main(t,5)
            host=permanent(t.own,"Goblin Trailblazer")
            attack(t,host)
            t.forward(lambda:t.request['kind']=='InputBlock')
            blockers=[c for c in t.opp['battlefield'] if c['name']=='Memnite']
            for b in blockers:t.choose(f"block:{b['id']}:{host['id']}")
            t.choose("ok")
            t.forward(lambda:t.request["kind"]=="AssignAmount")
            assert t.seat==2 and t.request["sourceCard"]["id"]==host["id"]
            rows=t.request['allocations']
            assert {r['targetId'] for r in rows}=={b['id'] for b in blockers}
            t.choose('confirm-amount')
            t.forward(lambda:t.view['phase']=='MAIN2')
            assert t.opp['life']==20
        return
    if target=='Redirect':
        with table({name:12,'Mountain':48},1,opponent={"Memnite":60}) as t:
            for turn in range(1,12,2):
                main(t,turn)
                t.use('hand','Mountain')
                if turn==1:
                    second(t)
                    play_other(t,'Memnite')
            t.use('hand',name)
            main(t,13)
            host=permanent(t.own,name)
            attack(t,host)
            t.forward(lambda:t.request['kind']=='AssignAmount')
            assert t.seat==1
            rows=t.request['allocations']
            mem=permanent(t.opp,'Memnite')
            dest=next(o for o in rows if o["targetId"]==mem['id'])
            for row in rows:
                for _ in range(row["amount"]):t.choose("amount-sub:"+str(row["id"]))
            for _ in range(4):t.choose("amount-add:"+str(dest["id"]))
            t.choose("confirm-amount")
            t.forward(lambda:t.view['phase']=='MAIN2')
            assert t.opp['life']==20 and not t.opp['battlefield']
        return
    discard=target in ("Dredge","Mayhem")
    helper="Olivia's Dragoon" if discard else "Universal Automaton"
    with table({name:12,LAND:30,helper:18},1,life=80) as t:
        for turn in range(1,10,2):
            main(t,turn)
            t.use('hand',LAND)
            if turn==3:
                pay(t,'BG' if discard else 'G')
                t.use("hand",helper)
                main(t,turn)
            if not discard and turn==7:break
        ally=permanent(t.own,helper)
        if discard:
            t.choose(key(ally))
            t.choose(key(next(z for z in t.own['hand'] if z['name']==name)))
            t.choose('ok')
            main(t,turn)
            card=next(z for z in t.own["graveyardCards"] if z["name"]==name)
            if target=="Mayhem":
                pay(t,'RGGGG')
                t.choose(key(card))
                main(t,turn)
                assert permanent(t.own,name)["power"]==10
            else:
                t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList" and t.view["turn"]==turn+2)
                assert "发掘" in t.request["message"] and t.seat==1
                assert any(o.get("card",{}).get("id")==card["id"] and o["card"]["zone"]=="Graveyard" for o in t.request["options"])
                grave=len(t.own["graveyardCards"])
                t.choose(key(card))
                t.choose("ok")
                main(t,turn+2)
                assert len(t.own["graveyardCards"])==grave+2 and any(c['name']==name for c in t.own["hand"])
            return
        attack(t,ally)
        t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2" and not t.view["stackCount"])
        web=target=="WebSlinging"
        pay(t,"WGG" if web else "BGGG")
        t.use("hand",name)
        label="蛛丝摆荡" if web else "自由奔跑"
        t.choose(next(k for k,v in t.options.items() if label in v))
        if web:
            assert key(ally) in t.options
            t.choose("cancel")
            assert permanent(t.own,helper)["id"]==ally["id"] and not t.view["stackCount"]
            t.use("hand",name)
            t.choose(next(k for k,v in t.options.items() if label in v))
            t.choose(key(ally))
            t.choose('ok')
        t.forward(lambda:not t.view["stackCount"])
        assert permanent(t.own,name)["printingKey"]==KEYS[name]
        assert any(c['name']==helper for c in t.own['battlefield'])!=web
