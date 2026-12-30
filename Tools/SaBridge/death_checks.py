"""Real multiseat requests for optional cast and death triggers."""
from pipeline_smoke import KEYS, table, main, pay, key, permanent

SPIRIT="Lantern Kami"
LAND="Mana Confluence"
WIPE="Wrath of God"


def check_trigger(name,spec,colors):
    kind=spec["target"]
    with table({name:10,SPIRIT:10,WIPE:10,LAND:30},1,life=40) as t:
        lands=0
        for turn in range(1,27,2):
            main(t,turn)
            if any(c["name"]==LAND for c in t.own["hand"]):
                t.use("hand",LAND)
                lands+=1
            if kind=="Soulshift" and turn in (3,7):
                pay(t,"W")
                t.use("hand",SPIRIT)
                main(t,turn)
                continue
            if lands>=len(colors) and (kind!="Soulshift" or turn>7):
                pay(t,colors)
                t.use("hand",name)
                main(t,turn)
                break
        else:
            raise AssertionError(name)
        turn+=2
        main(t,turn)
        if kind=="Extort":
            pay(t,"BW")
            t.use("hand",SPIRIT)
        else:
            for i in range(4):
                if lands>=4:
                    break
                t.use("hand",LAND)
                lands+=1
                if lands<4:
                    turn+=2
                    main(t,turn)
            pay(t,"GGWW")
            t.use("hand",WIPE)
            for extra in spec.get("extraChecks",()):
                assert extra["target"]=="Extort"
                assert t.view["stackItems"][0]["description"]==extra["trigger"]
                t.forward(lambda:t.request["kind"]=="InputConfirm" or t.view["stackCount"]==1)
                if t.request["kind"]=="InputConfirm":
                    assert "敲诈" in t.request["message"]
                    t.choose("no")
            t.forward(lambda:t.request["kind"]=="InputSelectTargets" or any(x["kind"]=="trigger" for x in t.view["stackItems"]))
        if kind=="Soulshift":
            req=t.request
            assert req["kind"]=="InputSelectTargets" and req["abilityKind"]=="trigger"
            assert req["abilityText"]==spec["trigger"] and req["sourceCard"]["printingKey"]==KEYS[name]
            targets=[c for c in t.own["graveyardCards"] if c["name"]==SPIRIT]
            assert len(targets)==2 and set(t.options)==set(map(key,targets))
            assert req["sourceCardId"]==next(c["id"] for c in t.own["graveyardCards"] if c["name"]==name)
            t.choose(key(permanent(t.own,LAND)),reject=True)
            t.choose(key(targets[1]))
            if "repeat-recovery" in spec.get("interactions",()):
                assert t.request["kind"]=="InputSelectTargets" and set(t.options)==set(map(key,targets))
                t.choose(key(targets[0]))
                for view in t.frame["views"]:
                    items=view["stackItems"]
                    assert [i["targets"][0]["id"] for i in items]==[c["id"] for c in targets]
                    assert all(i["description"]==spec["trigger"] and i["source"]["printingKey"]==KEYS[name]
                               and i["source"]["zone"]=="Graveyard" for i in items)
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                assert t.view["stackCount"]==1 and "精怪牌" in t.request["message"]
                t.choose("no")
        for view in t.frame["views"]:
            item=view["stackItems"][0]
            assert item["kind"]=="trigger" and item["description"]==spec["trigger"]
            source=item["source"]
            assert source["printingKey"]==KEYS[name]
            if kind!="Extort":
                assert source["zone"]=="Graveyard" and source in view["players"][0]["graveyardCards"]
            if kind=="Soulshift":
                dest,=item["targets"]
                assert dest["zone"]=="Graveyard" and dest["id"]==targets[1]["id"]
        before=t.view["players"]
        if kind!="Afterlife":
            t.forward(lambda:t.request["kind"]=="InputConfirm")
            assert t.seat==1 and set(t.options)=={"yes","no"}
            assert ("{W/B}" if kind=="Extort" else "精怪牌") in t.request["message"]
            t.choose("yes")
        main(t,turn)
        for view in t.frame["views"]:
            own,opp=view["players"]
            if kind=="Extort":
                assert own["life"]==before[0]["life"]+1 and opp["life"]==before[1]["life"]-1
                assert not any(own["manaPool"])
                permanent(own,SPIRIT)
            elif kind=="Soulshift":
                assert own["handCount"]==before[0]["handCount"]+1
                assert targets[0] in own["graveyardCards"] and targets[1] not in own["graveyardCards"]
            else:
                assert len(own["battlefield"])==lands+spec["ops"][0][1]
                for token in [c for c in own["battlefield"] if c["name"]!=LAND]:
                    assert token["token"] and token["tokenSourcePrintingKey"]==KEYS[name]
                    assert token["name"]=="Spirit Token" and token["currentColors"]==5
                    assert token["keywords"]==["FLYING"] and token["power"]==token["toughness"]==1
