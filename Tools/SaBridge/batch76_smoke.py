"""Two human seats, same worker as Unity. Confirm costs, decisions, outputs and rollback."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from equipment_smoke import key


def fuel_symbols(cost):
    return "".join("G"*int(s) if s.isdigit() else s for s in cost.split()
                   if s.isdigit() or s in "WUBRG")


def check_nonland(name, spec, colors):
    from pipeline_smoke import pay
    target = spec["target"]
    if spec.get("entryWindow"):
        from entry_checks import check
        return check(name,spec,colors)
    if spec.get("lifecycle"):
        from lifecycle_checks import check
        return check(name, spec, colors)
    if spec.get("graveAbility"):
        from combat_checks import check_grave
        check_grave(name, spec, fuel_symbols(spec["graveAbility"].split(":")[1]))
        if not spec.get("blockRequirement"):
            return
    if spec.get("combatTrigger"):
        from combat_checks import check_combat_trigger
        return check_combat_trigger(name,spec,colors)
    if spec.get("blockRequirement"):
        from combat_checks import check_forced_blocks
        return check_forced_blocks(name,spec,colors)
    if spec.get("phyrexian"):
        return check_phyrexian(name,spec)
    if spec.get("prowessCount"):
        check_repeated_prowess(name,spec,colors)
    if target in ("Soulshift","Extort","Afterlife"):
        from death_checks import check_trigger
        check_trigger(name,spec,colors)
        for extra in spec.get("extraChecks",()):
            check_trigger(name,extra,colors)
    if target == "ManaModes":
        from mana_checks import check_modes
        return check_modes(name,spec,colors)
    if target == "Formation":
        from combat_checks import check_formation
        return check_formation(name,spec,colors)
    if target == "Crew":
        from crew_checks import check_vehicle
        return check_vehicle(name, spec, colors)
    if target == "Prototype":
        return check_prototype(name, spec, colors)
    if target == "Morph":
        check_morph(name, spec)
    choice = target in ("Riot","Unleash","Fabricate")
    upkeep=target in ("Echo","Cumulative")
    for alt in range(2 if choice or target=="Bloodthirst" or upkeep else 1):
        damage = alt and target=="Bloodthirst"
        deck = {name:12, "Shock":4,"Mana Confluence":44} if damage else {name:12, "Mana Confluence":48}
        with table(deck,1,life=40) as t:
            lands = len(colors)+int(damage)
            if upkeep:
                lands=max(lands,len(fuel_symbols(spec["cost"]))*2)
            turn = 1
            for i in range(max(1,lands)):
                turn = 1+2*i
                main(t,turn)
                if lands:
                    t.use("hand","Mana Confluence")
            if damage:
                pay(t,"R")
                t.use("hand","Shock")
                t.choose("player:2")
                main(t,turn)
                assert t.opp["life"]==38
            pay(t,colors)
            t.use("hand",name)
            if target == "Morph" and t.request["kind"] == "dialog":
                assert len(t.options)==3 and "面朝下" in t.options["choice:1"]
                t.choose("choice:0")
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["source"]["printingKey"] == KEYS[name]
            if target=="Fabricate":
                t.forward(lambda:any(x["kind"]=="trigger" for x in t.view["stackItems"]))
                for view in t.frame["views"]:
                    item,=view["stackItems"]
                    assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name]
            if choice:
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                assert t.seat==1 and "+1/+1" in t.request["message"]
                if target=="Fabricate":
                    assert "自动机" in t.request["message"]
                    t.choose("choice:0",reject=True)
                t.choose("no" if alt else "yes")
            main(t,turn)
            source=permanent(t.own,name)
            assert source["printingKey"]==KEYS[name]
            if spec["creature"]:
                n=spec["ops"][0][1] if damage or choice and not alt else 0
                assert [source["power"],source["toughness"]]==[int(x)+n for x in spec["lines"][2][3:].split("/")]
            keys={k.split(":")[0].split(" from ")[0].upper().replace(" ","_") for k in spec["keys"]}
            if target=="Riot" and alt:
                keys.add("HASTE")
            if target=="Soulshift":
                keys.discard("SOULSHIFT")  # expanded into a change-zone trigger
            if target=="Morph":
                keys -= {"MORPH", "MEGAMORPH"}
            if target=="Fabricate":
                keys.discard("FABRICATE")
                tokens=[c for c in t.own["battlefield"] if c.get("token")]
                assert len(tokens)==spec["ops"][0][1]*alt
                assert len({c["id"] for c in tokens})==len(tokens)
                for token in tokens:
                    assert token["tokenSourcePrintingKey"]==KEYS[name]
                    assert token["name"]=="Servo Token" and token["currentColors"]==0
                    assert token["currentType"]=="Artifact Creature Servo"
                    assert not token["tapped"] and token["power"]==token["toughness"]==1
            assert keys==set(source["keywords"]),(keys,source["keywords"])
            if upkeep:
                multiplicity=2 if target=="Cumulative" else 1
                cost="".join("{"+x+"}" for x in spec["cost"].split())
                for n in range(1,multiplicity+1):
                    t.forward(lambda: t.view["stackCount"]>0)
                    for view in t.frame["views"]:
                        trigger,=view["stackItems"]
                        assert trigger["description"]==spec["trigger"]
                        assert trigger["source"]["printingKey"]==KEYS[name]
                    t.forward(lambda:t.request["kind"]=="InputConfirm")
                    assert t.view["turn"]==turn+2*n and t.view["phase"]=="UPKEEP"
                    assert t.seat==1 and cost*n in t.request["message"]
                    before=t.own["life"]
                    t.choose("no" if alt else "yes")
                    if alt:
                        assert any(c["name"]==name for c in t.own["graveyardCards"])
                        assert t.own["life"]==before
                        break
                    assert before-t.own["life"]==n*len(fuel_symbols(spec["cost"]))
                    assert permanent(t.own,name)["id"]==source["id"]
                    main(t,turn+2*n)
                if not alt and target=="Echo":
                    main(t,turn+4)
                    assert permanent(t.own,name)["id"]==source["id"]
                continue
            if target!="Mana":
                continue
            price=spec["cost"]
            fuel=fuel_symbols(price)
            tap="T" in price.split()
            sac="Sac<" in price
            if tap and spec["creature"] and "Haste" not in spec["keys"] or fuel:
                assert key(source) not in t.options
            for i in range(max(1,len(fuel)-lands+1)):
                turn+=2
                main(t,turn)
                if i+lands<len(fuel):
                    t.use("hand","Mana Confluence")
            pay(t,fuel)
            output,amount,life=spec["ops"][0]
            options = spec.get("combo","WUBRG") if output=="Any" else [output]
            if spec.get("mixed"):
                from itertools import combinations_with_replacement
                options = ["".join(pair) for pair in combinations_with_replacement("WUBRG",2)]
                amount=1
            elif spec.get("limitColors","Any")!="Any":
                options = spec["limitColors"]
            for color in options:
                before=t.own
                t.use("battlefield",name)
                if output=="Any" or life or sac:
                    symbol="".join("{"+c+"}" for c in color)*amount
                    assert "cancel" in t.options and len(t.options)==len(options)+1,t.options
                    if life:
                        assert all(f"支付{life}点生命" in v for k,v in t.options.items() if k!="cancel")
                    if sac:
                        assert all("牺牲" in v for k,v in t.options.items() if k!="cancel")
                    t.choose("cancel")
                    assert before==t.own
                    t.use("battlefield",name)
                    t.choose(next(k for k,v in t.options.items() if symbol in v.split("加")[-1]))
                assert t.own["manaPool"]==[color.count(c)*amount for c in "WUBRGC"],t.options
                assert t.own["life"]==before["life"]-life
                if spec.get("limitColors"):
                    assert key(source) not in t.options
                if spec.get("mixed") and color=="UR":
                    paid=t.own
                    pay(t,"G")
                    t.choose("undo-mana")
                    assert t.own==paid, "replaying a split mana choice lost the allocation"
                if sac:
                    assert not any(c["name"]==name for c in t.own["battlefield"])
                    assert any(c["name"]==name for c in t.own["graveyardCards"])
                else:
                    assert permanent(t.own,name)["tapped"]==tap
                t.choose("undo-mana")
                assert before==t.own


def check_repeated_prowess(name, spec, colors):
    from pipeline_smoke import pay
    from trigger_boost_smoke import check_trigger
    land="Mana Confluence"
    spell="Tormod's Crypt"
    with table({name:10, spell:10, "Memnite":10, land:30},1,life=40) as t:
        for i in range(len(colors)):
            turn=2*i+1
            main(t,turn)
            t.use("hand",land)
        pay(t,colors)
        t.use("hand",name)
        main(t,turn)
        src=permanent(t.own,name)
        def stats(n):
            for view in t.frame["views"]:
                c=permanent(view["players"][0],name)
                assert c["id"]==src["id"] and c["printingKey"]==KEYS[name]
                assert (c["power"],c["toughness"])==(src["power"]+n,src["toughness"]+n)
                assert not c.get("counters")
        stats(0)
        t.use("hand","Memnite")
        assert t.view["stackCount"]==1
        main(t,turn)
        stats(0)
        t.use("hand",spell)
        count=spec["prowessCount"]
        for done in range(count):
            for view in t.frame["views"]:
                *triggers,original=view["stackItems"]
                assert len(triggers)==count-done and original["source"]["name"]==spell
                for item in triggers:
                    check_trigger(item,src["id"],spec["trigger"])
            t.choose("ok")
            t.choose("ok")
            stats(done+1)
        main(t,turn)
        stats(count)
        main(t,turn+2)
        stats(0)


def check_morph(name, spec):
    from pipeline_smoke import pay
    cost = fuel_symbols(spec["cost"])
    with table({name:12, "Mana Confluence":48},1,life=40) as t:
        for i in range(3):
            main(t,1+2*i)
            t.use("hand","Mana Confluence")
        pay(t,"GGG")
        before = t.own
        t.use("hand", name)
        option, = [k for k,v in t.options.items() if v=="面朝下施放 {3} · 2/2"]
        t.choose("cancel")
        assert before==t.own
        t.use("hand", name)
        t.choose(option)
        for view in t.frame["views"]:
            item,=view["stackItems"]
            source=item["source"]
            assert source["faceDown"] and not source["printingKey"]
            assert item["description"]=="面朝下的生物咒语"
            assert not source["keywords"] and not source["manaCost"]
            assert [source["power"],source["toughness"]]==[2,2]
        main(t,5)
        private = permanent(t.own,"面朝下的生物")
        assert private["knownFacePrintingKey"]==KEYS[name] and private["knownFaceName"]
        assert "".join("{"+m+"}" for m in spec["cost"].split()) in private["knownFaceRules"]
        public = permanent(t.frame["views"][1]["players"][0],"面朝下的生物")
        assert not public["printingKey"] and not public["currentRules"] and not public["keywords"]
        assert public["faceDown"] and key(private) not in t.options
        for i in range(max(1,len(cost)-3)):
            main(t,7+2*i)
            if 3+i<len(cost):
                t.use("hand","Mana Confluence")
        pay(t,cost)
        t.choose(key(private))
        assert not t.view["stackCount"] and not any(t.own["manaPool"])
        n = spec["ops"][0][1]
        keys={k.upper().replace(" ","_") for k in spec["keys"] if ":" not in k}
        if any(k.startswith("Protection:") for k in spec["keys"]):
            keys.add("PROTECTION")
        for view in t.frame["views"]:
            card=permanent(view["players"][0],name)
            assert card["id"]==private["id"] and card["printingKey"]==KEYS[name]
            assert [card["power"],card["toughness"]]==[int(x)+n for x in spec["lines"][2][3:].split("/")]
            assert set(card["keywords"])==keys
            assert sum(c["count"] for c in card.get("counters",[]) if c["kind"]=="P1P1")==n


def check_phyrexian(name,spec):
    generic,*symbols=spec["lines"][0].split(":")[1].split()
    count=len(symbols)
    assert count==spec["phyrexian"]
    color=symbols[0][0]
    land=dict(W="Plains",U="Island",B="Swamp",R="Mountain",G="Forest")[color]
    printed="{"+generic+"}"+("{"+color+"/P}")*count
    keys={k.upper().replace(" ","_") for k in spec["keys"]}
    for paid in range(count+1):
        with table({name:12,land:48},1) as t:
            for i in range(int(generic)+count):
                turn=1+2*i
                main(t,turn)
                t.use("hand",land)
                if i+1==int(generic):
                    t.use("hand",name)
                    assert set(t.options)=={"choice:0","cancel"} and t.options["choice:0"]==f"支付 {{{generic}}} 和 {count*2} 点生命",t.options
                    t.choose("cancel")
            before=t.own
            t.use("hand",name)
            assert t.request["kind"]=="dialog" and t.request["sourceCard"]["printingKey"]==KEYS[name]
            assert len(t.options)==count+2,t.options
            for j in range(count+1):
                label="支付 {"+generic+"}"+("{"+color+"}")*(count-j)+(f" 和 {j*2} 点生命" if j else "")
                assert t.options[f"choice:{j}"]==label,t.options
            old=t.request["requestId"]
            t.choose("cancel")
            assert t.own==before and not t.view["stackCount"]
            t.use("hand",name)
            t.choose("choice:0",reject=True,stale=old)
            t.choose(f"choice:{count+1}",reject=True)
            t.choose(f"choice:{paid}")
            for view in t.frame["views"]:
                item,=view["stackItems"]
                assert item["source"]["manaCost"]==printed and item["source"]["printingKey"]==KEYS[name]
                player=view["players"][0]
                assert player["life"]==20-2*paid
                assert sum(c["tapped"] for c in player["battlefield"])==int(generic)+count-paid
            main(t,turn)
            card=permanent(t.own,name)
            assert card["printingKey"]==KEYS[name] and card["manaCost"]==printed
            assert set(card["keywords"])==keys,card["keywords"]
            assert [card["power"],card["toughness"]]==list(map(int,spec["lines"][2][3:].split("/")))


def check_prototype(name, spec, colors):
    from pipeline_smoke import pay
    _, p, q = spec["ops"][0]
    cost = "".join("{"+x+"}" for x in spec["cost"].split())
    label = f"试作 {cost} · {p}/{q}"
    keys = {k.split(":")[0].upper() for k in spec["keys"]}
    for alt in (False, True):
        fuel = fuel_symbols(spec["cost"]) if alt else colors
        with table({name:12,"Mana Confluence":48},1,life=40) as t:
            for i in range(len(fuel)):
                turn=1+2*i
                main(t, turn)
                t.use("hand", "Mana Confluence")
            if alt:
                pay(t, fuel)
            before = t.own
            t.use("hand", name)
            assert label in t.options.values() and len(t.options)==(2 if alt else 3), t.options
            t.choose("cancel")
            assert t.own == before
            t.use("hand", name)
            t.choose("choice:0")
            expected = [p,q] if alt else list(map(int,spec["lines"][2][3:].split("/")))
            def inspect(card):
                assert card["printingKey"]==KEYS[name]
                assert set(card["keywords"])==keys, card
                assert card["manaCost"]==(cost if alt else "{"+str(len(colors))+"}"),card
                assert [card["power"],card["toughness"]]==expected,card
            for view in t.frame["views"]:
                inspect(view["stackItems"][0]["source"])
            main(t,turn)
            card=permanent(t.own,name)
            inspect(card)
            if alt:
                assert [card["effectiveBasePower"],card["effectiveBaseToughness"]]==expected


if __name__=="__main__":
    from combat_checks import check_competing_blocks
    check_competing_blocks()
    # An untrusted client may replay a now-stale color choice after rollback.
    with table({"Black Lotus":12,"Mana Confluence":48},1) as t:
        main(t,1)
        t.use("hand","Black Lotus")
        main(t,1)
        before=t.own
        t.use("battlefield","Black Lotus")
        old=t.request["requestId"]
        blue=next(k for k,v in t.options.items() if "{U}{U}{U}" in v)
        t.choose(blue)
        t.choose("undo-mana")
        t.use("battlefield","Black Lotus")
        t.choose(blue,reject=True,stale=old)
        t.choose("cancel")
        assert before==t.own
        print("PASS stale sacrifice choice after rollback")
