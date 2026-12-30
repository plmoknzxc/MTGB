"""Pay squad twice, inspect copied printings and order the attack triggers."""
from land_smoke import table,KEYS
from static_smoke import main
from delve_smoke import mill,cards,submit

LAND="Mana Confluence"

def check(name,spec,colors):
    from pipeline_smoke import pay
    grave=spec['target']=='GraveSquad'
    pool={LAND:25,"Tome Scour":20,name:15} if grave else {name:10,LAND:50}
    with table(pool,1,life=60) as t:
        for turn in range(1,6 if grave else 14,2):
            main(t,turn)
            t.use("hand",LAND)
            if grave and turn<5:
                pay(t,"U")
                mill(t,turn)
        pay(t,colors+([] if grave else ["W"]*4))
        before=t.own
        t.use("hand",name)
        assert "小队" in t.request["message"] and "choice:2" in t.options
        t.choose("cancel")
        assert before==t.own
        t.use("hand",name)
        t.choose("choice:2")
        if grave:
            assert t.request["minCount"]==t.request["maxCount"]==8
            ids=[o["id"] for o in cards(t)]
            assert len(ids)==12
            for k in ids[-7:]:t.choose(k)
            assert "ok" not in t.options
            t.choose("cancel")
            assert before==t.own
            t.use("hand",name)
            t.choose("choice:2")
            for k in ids[-8:]:t.choose(k)
            t.choose("ok")
            assert len(t.own["exileCards"])==8 and len(t.own["graveyardCards"])==4
        t.forward(lambda:any(i["kind"]=="trigger" for i in t.view["stackItems"]))
        assert "小队" in t.view["stackItems"][0]["description"]
        main(t,turn)
        def team():
            return [c for c in t.own["battlefield"] if c["name"]==name]
        assert len(team())==3 and sum(bool(c.get("token")) for c in team())==2
        assert all(c["printingKey"]==KEYS[name] and c['power']==2 for c in team())
        if grave:return
        main(t,turn+2)
        t.forward(lambda:t.request['kind']=='InputAttack')
        for c in team():t.choose(f"attack:{c['id']}:player:2")
        t.choose("ok")
        t.forward(lambda:"submit-order" in t.options)
        order=[o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
        assert {x["source"]["id"] for x in order}=={c["id"] for c in team()}
        assert all("战嚎" in x["description"] for x in order)
        submit(t,[3,1,2])
        assert len(t.view["stackItems"])==3
        assert all("战嚎" in i["description"] for i in t.view["stackItems"])
        t.forward(lambda:not t.view["stackCount"])
        assert [c["power"] for c in team()]==[4,4,4]
