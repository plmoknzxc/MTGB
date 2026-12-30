"""Exercise delve with real graveyard IDs, then order multiple Regent triggers."""
import json
from land_smoke import table
from static_smoke import main

DRAGON = "Murktide Regent"


def mill(t, turn):
    t.use("hand", "Tome Scour")
    t.choose("player:"+str(t.first))
    main(t, turn)


def cards(t):
    return [o for o in t.request["options"] if "card" in o]


def pick(t, spells, n):
    pool = cards(t)
    assert all(o["card"]["zone"] == "Graveyard" for o in pool)
    assert {o["card"]["id"] for o in pool} == {c["id"] for c in t.own["graveyardCards"]}
    ids = [o["id"] for o in pool if o["card"]["name"]=="Tome Scour"][:spells]
    ids += [o["id"] for o in pool if o["card"]["name"]!="Tome Scour"][:n-spells]
    assert len(ids)==n
    for i, key in enumerate(ids):
        if i<t.request["minCount"]:
            assert "ok" not in t.options
        t.choose(key)
        assert t.request["selectedCount"]==i+1
    assert "ok" in t.options
    return ids


def dragon(t, spells, n):
    before = t.own
    t.use("hand", DRAGON)
    assert t.request["kind"]=="InputSelectCardsFromList"
    assert "掘穴" in t.request["message"]
    assert t.request["minCount"]==7-sum(not c["tapped"] for c in before["battlefield"] if c["land"])
    assert t.request["maxCount"]==5
    t.choose("ok",reject=True)
    old = t.request["requestId"]
    first = cards(t)[0]["id"]
    t.choose(first)
    t.choose(first)
    assert t.request["selectedCount"]==0
    t.choose(first)
    t.choose("cancel")
    assert t.own==before
    t.use("hand", DRAGON)
    t.choose(first,reject=True,stale=old)
    chosen=pick(t,spells,n)
    assert t.own==before
    t.choose("ok")
    gone = {c["id"] for c in before["graveyardCards"]}-{c["id"] for c in t.own["graveyardCards"]}
    assert set(chosen)=={"card:"+str(i) for i in gone}
    assert t.own["exileCount"]==before["exileCount"]+n


def stats(t):
    for v in t.frame["views"]:
        for c in v["players"][t.first-1]["battlefield"]:
            if c["name"]==DRAGON:
                n = c["power"]-3
                assert c["toughness"]==3+n
                assert c.get("counters",[])==([{"kind":"P1P1","label":"+1/+1","count":n}] if n else [])
    return sorted(c["power"] for c in t.own["battlefield"] if c["name"]==DRAGON)


def single(first):
    with table({"Island":30,"Tome Scour":15,DRAGON:15} if first==1 else
               {"Island":25,"Tome Scour":15,DRAGON:20},first) as t:
        t.use("hand","Island")
        mill(t,1)
        main(t,3)
        t.use("hand","Island")
        dragon(t,1,5)
        main(t,3)
        assert stats(t)==[4]


def submit(t, ids, reject=False):
    msg=dict(type="respond", session="mana",seat=t.seat,option="submit-order",
             requestId=t.request["requestId"],order=ids)
    prev=t.frame
    t.proc.stdin.write(json.dumps(msg)+"\n")
    t.proc.stdin.flush()
    if reject:
        assert json.loads(t.proc.stdout.readline())["type"]=="rejected"
    t.read()
    if reject:
        assert t.frame==prev


def multiple():
    with table({"Island":20,"Tome Scour":25,DRAGON:15},1) as t:
        for turn in (1,3,5):
            main(t,turn)
            t.use("hand","Island")
            if turn < 5:
                mill(t,turn)
        dragon(t,1,4)
        main(t,5)
        assert stats(t)==[4]
        main(t,7)
        mill(t,7)
        dragon(t,2,5)
        assert len(t.view["stackItems"])==3
        assert [item["kind"] for item in t.view["stackItems"]]==["trigger","trigger","spell"]
        main(t,7)
        assert stats(t)==[5,6]
        main(t,9)
        dragon(t,1,4)
        assert t.request["kind"]=="OrderAbilities",t.request
        order={o["ability"]["id"]:o["ability"]["source"]["id"] for o in t.request["options"] if "ability" in o}
        assert len(set(order.values()))==2
        for bad in ([],[1],[1,1],[1,3]):
            submit(t,bad,True)
        t.choose("order:1",reject=True)
        submit(t,[2,1])
        triggers=t.view["stackItems"][:2]
        assert [c["source"]["id"] for c in triggers]==[order[2],order[1]]
        assert all("+1/+1" in item["description"] for item in triggers)
        main(t,9)
        assert stats(t)==[4,6,7]


if __name__=="__main__":
    for seat in (1,2):
        single(seat)
    multiple()
    print("PASS delve, exact payment, counters, simultaneous triggers and order")
