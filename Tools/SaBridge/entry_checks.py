"""Entry counters and the controller's actual protocol choices."""
from land_smoke import KEYS,table
from static_smoke import main,permanent
from evasion_smoke import play_other
from equipment_smoke import key

def check(name,spec,colors):
    from pipeline_smoke import pay
    kind=spec["entryWindow"]
    n=spec["ops"][0][1]
    tap=kind in ("Convoke","Improvise")
    burst=any(k.endswith("Sunburst") for k in spec["keys"])
    riot="Riot" in spec["keys"]
    for mode in range(2 if kind in ("Adamant","Transfer","Devour","Sunburst") else 1):
        other={"Swamp":36,"Murder":24} if kind=="Transfer" else {"Memnite":60}
        with table({name:12,"Memnite":12,"Mana Confluence":36},1,life=40,opponent=other) as t:
            lands=0
            for turn in range(1,31,2):
                main(t,turn)
                if any(c["name"]=="Mana Confluence" for c in t.own["hand"]):
                    t.use("hand","Mana Confluence")
                    lands+=1
                if turn==1 and (tap or kind in ("Transfer","Devour")):
                    t.use("hand","Memnite")
                    main(t,turn)
                    ally=key(permanent(t.own,"Memnite"))
                if mode and kind=="Transfer" and turn>1 and any(c["name"]=="Memnite" for c in t.own["hand"]) and len([c for c in t.own["battlefield"] if c["name"]=="Memnite"])==1:
                    t.use("hand","Memnite")
                    main(t,turn)
                if lands>=len(colors) and (kind!="Transfer" or turn>=(7 if mode else 5)):
                    break
                if kind=="Transfer" and turn<5:
                    t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                    play_other(t,"Swamp")
            assert lands>=len(colors)
            if kind=="Adamant":
                color="R" if "Adamant$ Red" in spec["keys"][-1] else "W"
                colors=[color]* (3 if mode else 2)+["U"]*(len(colors)-(3 if mode else 2))
            if burst and mode:
                colors=list(("WUBRGG")[:len(colors)])
            pay(t,colors[:-1] if tap else colors)
            t.use("hand",name)
            if tap:
                assert t.request["kind"]=="InputSelectCardsFromList"
                assert ("召集" if kind=="Convoke" else "拼造") in t.request["message"]
                t.choose(ally)
                t.choose("cancel")
                assert not permanent(t.own,"Memnite")["tapped"]
                t.use("hand",name)
                t.choose(ally)
                t.choose("ok")
                assert permanent(t.own,"Memnite")["tapped"]
            assert t.view["stackItems"][0]["source"]["printingKey"]==KEYS[name]
            if riot:
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                assert "+1/+1" in t.request["message"]
                t.choose("yes" if mode else "no")
            if kind=="Devour":
                t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
                assert spec["trigger"]==t.request["message"]
                t.choose(key(permanent(t.own,"Mana Confluence")),reject=True)
                t.choose(ally)
                if not mode:
                    t.choose(ally)
                t.choose("ok")
            main(t,turn)
            host=permanent(t.own,name)
            delta=n*mode if kind in ("Adamant","Devour") else n
            if burst:
                delta=len(set(colors))
            if riot:
                delta+=mode
                assert host["summoningSick"]==bool(mode)
            assert [host["power"],host["toughness"]]==[int(x)+delta for x in spec["lines"][2][3:].split("/")]
            assert sum(c["count"] for c in host.get("counters",[]))==abs(delta)
            if kind=="Devour":
                assert any(c["name"]=="Memnite" for c in t.own["graveyardCards"])==bool(mode)
            if kind=="Transfer":
                t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,"Swamp")
                play_other(t,"Murder")
                t.choose(key(host))
                if mode:
                    t.forward(lambda:t.seat==1 and t.request["kind"]=="InputSelectTargets")
                    assert len(t.options)==2 and ally in t.options and t.request["abilityText"]==spec["trigger"]
                    t.choose(ally)
                else:
                    t.forward(lambda:any(i["kind"]=="trigger" for i in t.view["stackItems"]))
                for view in t.frame["views"]:
                    item=view["stackItems"][0]
                    assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                t.choose("yes" if mode else "no")
                t.forward(lambda:not t.view["stackCount"])
                assert next(c for c in t.own["battlefield"] if key(c)==ally)["power"]==1+delta*mode
