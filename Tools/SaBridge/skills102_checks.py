"""Protocol scenarios for combined abilities. Use real cards, hidden views and MTGB request IDs."""
from land_smoke import table,KEYS
from static_smoke import main,permanent
from equipment_smoke import key

def check(name,spec,colors):
    from pipeline_smoke import pay
    target=spec["target"]
    if target in ("Cascade","Provoke"):
        from events99_checks import check as existing
        return existing(name,spec,colors)
    land="Snow-Covered Island" if target=="Snow" else "Mana Confluence"
    helper={"Devour":"Memnite","Graft":"Memnite","Revolt":"Lotus Petal","Increment":"Hill Giant","Shield":"Shock"}.get(target)
    deck={name:12,helper:14,land:34} if helper else {name:12,land:48}
    with table(deck,1,life=80) as t:
        turn=1
        n=len(colors)
        if target=="Kicker":n+=int(spec['cost'])
        if target=="Blitz":n=4
        if target=="Devour":
            t.use("hand",helper)
            main(t,turn)
        for i in range(n):
            turn=1+2*i
            main(t,turn)
            t.use("hand",land)
        if target=="Revolt":
            t.use("hand",helper)
            main(t,turn)
            t.use("battlefield",helper)
            if 'cancel' in t.options:
                t.choose(next(k for k in t.options if k!='cancel'))
            if t.request["kind"]=="dialog":t.color("G")
        elif target!="Snow":pay(t,colors+['G']*(n-len(colors)))
        assert t.use("hand",name)['printingKey']==KEYS[name]
        if target in ("Blitz","Kicker"):
            prefix="急袭" if target=="Blitz" else "增幅"
            t.choose(next(k for k,v in t.options.items() if v.startswith(prefix)))
        if target=="Devour":
            if "召集" in t.request.get("message",""):
                t.choose("ok")
            t.forward(lambda:t.request['kind']=='InputSelectCardsFromList' and "吞噬" in t.request["message"])
            t.choose(key(permanent(t.own,helper)))
            t.choose("ok")
        main(t,turn)
        if target=="ZeroToughness":
            assert any(c["name"]==name for c in t.own["graveyardCards"])
            return
        c=permanent(t.own,name)
        assert c['printingKey']==KEYS[name]
        if target in ("Devour","Kicker","Graft","Revolt","Shield"):
            assert c["counters"][0]["count"]=={"Feaster of Fools":2,"Kavu Primarch":4}.get(name,1)
        if target=="Devour":assert any(z["name"]==helper for z in t.own['graveyardCards'])
        if target=="Blitz":
            main(t,turn+2)
            assert any(z["name"]==name for z in t.own['graveyardCards'])
        if target=="Bottom":
            main(t,turn+2)
            assert not t.opp['hand']
        if target=="Graft":
            t.use("hand",helper)
            t.forward(lambda:'yes' in t.options)
            t.choose("yes")
            main(t,turn)
            assert permanent(t.own,helper)["power"]==2 and any(z["name"]==name for z in t.own["graveyardCards"])
        if target in ("Increment","Shield"):
            while True:
                turn+=2
                main(t,turn)
                if target=="Shield" or sum(x["name"]==land for x in t.own["battlefield"])>=4:break
                t.use("hand",land)
            pay(t,"R" if target=="Shield" else "RGGG")
            t.use("hand",helper)
            if target=="Shield":t.choose(key(c))
            main(t,turn)
            now=permanent(t.own,name)
            if target=="Shield":assert not now.get("counters")
            else:assert now["power"]==c["power"]+1
        if target=="Mobilize":
            main(t,turn+2)
            t.forward(lambda:t.request['kind']=='InputAttack' and t.seat==1)
            t.choose('attack:'+str(c['id'])+':player:2')
            t.choose('ok')
            while t.request['kind']=='InputSelectMany' or 'choice:0' in t.options:
                t.choose(next(iter(t.options)))
            t.forward(lambda:any(z.get("token") for z in t.own["battlefield"]))
            tokens=[z for z in t.own["battlefield"] if z.get("token")]
            assert len(tokens)==int(spec["cost"])
            assert all(z["attacking"] and z["tapped"] and z["power"]==1 for z in tokens)
            if len(tokens)>1:
                from delve_smoke import submit
                t.forward(lambda:"submit-order" in t.options)
                order=[o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
                assert {x["source"]["id"] for x in order}=={x["id"] for x in tokens}
                assert all("牺牲" in x["description"] for x in order)
                submit(t,[1,1,3],True)
                submit(t,[3,1,2])
            main(t,turn+4)
            assert not any(z.get("token") for z in t.own["battlefield"])
