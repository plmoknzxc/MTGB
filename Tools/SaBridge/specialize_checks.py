"""Exercise white through green discard choices against each physical printing."""
from land_smoke import table
from static_smoke import main, permanent
from equipment_smoke import key

def viconia(name):
    from pairs167_checks import drive
    from viconia import SUFFIXES
    for i,land in enumerate(["Plains","Island","Swamp","Mountain","Forest"]):
        pool={name:10,"Blood Pet":10,"Swamp":30}
        pool[land]=pool.get(land,0)+10
        with table(pool,1) as t:
            def quiet():
                return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"] and t.seat==1
            def held(n):
                return any(c["name"]==n for c in t.own["hand"])
            for turn in range(1,50,2):
                main(t,turn)
                if held("Swamp"):t.use("hand","Swamp")
                if (all(held(n) for n in (land,name,"Blood Pet")) and
                        sum(c["name"]=="Swamp" for c in t.own["battlefield"])>=4):
                    break
            else:raise AssertionError("missing setup")
            t.use("hand","Blood Pet");drive(t,quiet)
            t.use("battlefield","Blood Pet");drive(t,quiet)
            t.use("hand",name);drive(t,quiet)
            main(t,turn+2)
            c=permanent(t.own,name)
            t.choose(key(c))
            assert "精进" in t.options["choice:0"] and "放逐" in t.options["choice:1"]
            t.choose("choice:1")
            pick=next(o for o in t.request["options"] if o.get("card",{}).get("name")=="Blood Pet")
            assert pick["card"]["zone"]=="Graveyard"
            t.choose(pick["id"]);drive(t,quiet)
            assert t.own["exileCards"][0]["name"]=="Blood Pet"
            t.choose(key(c));t.choose("choice:0")
            t.choose(key(next(z for z in t.own["hand"] if z["name"]==land)))
            t.choose("ok")
            def pending():
                return t.request["kind"]=="InputSelectTargets"
            for _ in range(60):
                if quiet():break
                if pending():
                    targets=[o for o in t.request["options"] if o.get("card")]
                    if targets:
                        assert targets[0]["card"]["zone"]=="Exile"
                        t.choose(targets[0]["id"])
                    else:t.choose("ok")
                elif "yes" in t.options:t.choose("yes")
                else:t.choose("ok")
            assert quiet()
            for view in t.frame["views"]:
                face=next(k for k in view["players"][0]["battlefield"] if k["id"]==c["id"])
                assert face["stateName"]=="Specialize"+"WUBRG"[i] and face["printingKey"]==c["printingKey"]
                assert face["name"]=="Viconia, "+SUFFIXES[i] and "幻变" in face["currentRules"]
            assert len(t.own["exileCards"])==1
            if i!=0:
                made=max((c for c in t.own["hand"] if c["name"]=="Blood Pet"),key=lambda c:c["id"])
                t.choose(key(made));drive(t,quiet)
            copy=permanent(t.own,"Blood Pet")
            assert copy["power"]==[1,1,1,2,3][i]
            if i==2:assert (t.own["life"],t.opp["life"])==(22,18)


def check(name,spec):
    if name.startswith("Viconia,"):return viconia(name)
    color="Mountain" if name.startswith("Karlach,") else "Forest"
    for index,basic in enumerate(["Plains","Island","Swamp","Mountain","Forest"]):
        cards={name:12,color:32}
        cards[basic]=cards.get(basic,0)+16
        with table(cards,1) as t:
            cost=int(spec["cost"][1])
            for turn in range(1,2*cost+1,2):
                main(t,turn)
                land=next((c for c in t.own["hand"] if c["name"]==color),None)
                t.use("hand",color if land else basic)
                if turn==3:
                    t.use("hand",name)
            main(t,5 if cost==2 else 2*cost-1)
            c=permanent(t.own,name)
            t.choose(key(c))
            assert t.request["kind"]=="InputSelectCardsFromList" and "精进" in t.request["message"]
            t.choose("cancel")
            t.choose(key(c))
            card=next(c for c in t.own["hand"] if c["name"]==basic)
            t.choose(key(card))
            t.choose("ok")
            assert any(k["name"]==basic for k in t.own["graveyardCards"])
            assert t.view["stackCount"]==1
            for _ in range(36):
                if not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
                    break
                if "no" in t.options:
                    t.choose("no")
                elif t.request["kind"]=="Scry":
                    t.choose("confirm-scry" if "confirm-scry" in t.options else next(i for i in t.options if i.startswith("scry-bottom:")))
                else:
                    t.choose("ok")
            assert not t.view["stackCount"]
            for v in t.frame["views"]:
                face=next(obj for obj in v["players"][0]["battlefield"] if obj["id"]==c["id"])
                assert face["stateName"]=="Specialize"+"WUBRG"[index]
                assert face["printingKey"]==c["printingKey"] and face["name"]!=name
                assert any("\u4e00"<=x<="\u9fff" for x in face["currentRules"])
                assert "精进" not in face["currentRules"].split("\\n")[0]
    if name=="Jaheira, Harper Emissary":
        multicolor_cost()
        boon()
    if name=="Karlach, Raging Tiefling":
        for first in (True,False):
            graveyard_order(name,first)

def boon():
    name="Jaheira, Harper Emissary"
    with table({name:12,"Forest":18,"Mountain":18,"Memnite":12},1) as t:
        for turn in (1,3):
            main(t,turn)
            t.use("hand","Forest")
        t.use("hand",name)
        main(t,5)
        t.use("battlefield",name)
        t.choose(key(next(c for c in t.own["hand"] if c["name"]=="Mountain")))
        t.choose("ok")
        main(t,5)
        t.use("hand","Memnite")
        main(t,5)
        assert permanent(t.own,"Memnite")["power"]==2
        t.use("hand","Memnite")
        main(t,5)
        assert sorted(c["power"] for c in t.own["battlefield"] if c["name"]=="Memnite")==[1,2]
def multicolor_cost():
    name="Jaheira, Harper Emissary"
    with table({name:12,"Forest":18,"Watchwolf":18,"Memnite":12},1) as t:
        for turn in (1,3):
            main(t,turn)
            t.use("hand","Forest")
        t.use("hand",name)
        main(t,5)
        t.use("hand","Memnite")
        main(t,5)
        t.use("battlefield",name)
        t.choose(key(next(c for c in t.own["hand"] if c["name"]=="Watchwolf")))
        t.choose("ok")
        t.forward(lambda:t.request["kind"]=="dialog")
        assert t.options=={"choice:0":"白色","choice:1":"绿色"}
        t.choose("choice:0")
        assert "消灭" in t.request["message"]
        t.choose("ok")
        assert "+1/+1" in t.request["message"]
        t.choose(key(permanent(t.own,"Memnite")))
        t.choose("ok")
        main(t,5)
        assert permanent(t.own,"Memnite")["power"]==2

def graveyard_order(name,first):
    # Discard on cleanup, activate from the graveyard. The Knight always gets
    # the boost, Karlach only gets it if she returns before the pump resolves.
    with table({name:12,'Mountain':32,'Plains':16},1) as t:
        main(t,3)
        t.forward(lambda:t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
        victim=next(c for c in t.own["hand"] if c["name"]==name)
        t.choose(key(victim))
        if t.request["kind"]=="InputSelectCardsFromList":t.choose("ok")
        for turn in (5,7,9,11,13,15):
            main(t,turn)
            t.use("hand","Mountain" if any(c["name"]=="Mountain" for c in t.own["hand"]) else "Plains")
        c=next(c for c in t.own['graveyardCards'] if c["name"]==name)
        t.choose(key(c))
        t.choose(key(next(c for c in t.own['hand'] if c['name']=='Plains')))
        t.choose('ok')
        t.forward(lambda:t.request["kind"]=="OrderAbilities")
        abilities=[o["ability"] for o in t.request["options"] if "ability" in o]
        assert len(abilities)==2 and "移回战场" in abilities[0]["description"] and "骑士" in abilities[1]["description"]
        from delve_smoke import submit
        submit(t,[o['id'] for o in (abilities if first else reversed(abilities))])
        main(t,15)
        for v in t.frame["views"]:
            squad={c["name"]:c["power"] for c in v["players"][0]["battlefield"] if not c["land"]}
            assert squad=={"Karlach, Tiefling Zealot":5 if first else 4,"Knight Token":3}
