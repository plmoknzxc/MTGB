"""Select the actual escape costs, including a two-zone payment and rollback."""
from land_smoke import table,KEYS
from static_smoke import main,permanent
from delve_smoke import mill,cards
from lifecycle_checks import landcycle

LAND="Mana Confluence"

def check(name,spec,colors):
    from pipeline_smoke import pay
    lunar=spec["target"]=="LandEscape"
    n=5 if lunar else 3
    if lunar:
        landcycle(name,[["Basic","2"]])
    with table({LAND:32,"Tome Scour":14,name:14},1,life=80) as t:
        for turn in range(1,2*len(colors),2):
            main(t,turn)
            t.use("hand",LAND)
            if turn==1:
                pay(t,"U")
                mill(t,turn)
        pay(t,colors)
        before=t.own
        for cancel in (True,False):
            source=t.use("graveyardCards",name)
            if lunar:
                assert "逸脱" in t.request["message"] and len(cards(t))==6
                assert all(o["card"]["land"] for o in cards(t))
                land=cards(t)[-1]
                t.choose(land["id"])
                t.choose("ok")
            assert t.request["minCount"]==t.request["maxCount"]==n
            assert "逸脱" in t.request["message"] and t.request["sourceCard"]["id"]==source["id"]
            assert {o["card"]["id"] for o in cards(t)}=={c["id"] for c in before["graveyardCards"]}-{source["id"]}
            paid=cards(t)[-n:]
            for o in paid:
                assert "ok" not in t.options
                t.choose(o["id"])
            assert t.own==before
            t.choose("cancel" if cancel else "ok")
            if cancel:assert t.own==before
        removed={c["id"] for c in before["graveyardCards"]}-{c["id"] for c in t.own["graveyardCards"]}
        assert removed=={source["id"]}|{o["card"]["id"] for o in paid}
        if lunar:
            assert {c["id"] for c in before["battlefield"]}-{c["id"] for c in t.own["battlefield"]}=={land["card"]["id"]}
        assert len(t.own["exileCards"])==n+int(lunar)
        for v in t.frame["views"]:
            spell,=[i for i in v["stackItems"] if i["kind"]=="spell"]
            assert spell["castFrom"]=="Graveyard" and spell["source"]["printingKey"]==KEYS[name]
            if not lunar:
                trigger,=[i for i in v["stackItems"] if i["kind"]=="trigger"]
                assert "倾曳" in trigger["description"]
        if not lunar:
            t.forward(lambda:t.request["kind"]=="InputConfirm")
            assert "倾曳" in t.request["message"]
            t.choose("no")
        main(t,turn)
        assert permanent(t.own,name)["power"]==(6 if lunar else 4)
