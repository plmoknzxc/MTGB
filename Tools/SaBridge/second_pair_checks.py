"""Real client requests for the M12 pairing and sibling cards."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import table, KEYS
from static_smoke import main, permanent
from limited_window_checks import resolve


def attack(t, card):
    t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
    t.choose(f"attack:{card['id']}:player:2")
    t.choose("ok")


def check(name, spec, colors):
    from pipeline_smoke import pay
    case = spec["target"]
    if name == "Cenote Scout":
        # Reverse deck input to also expose a nonland for the fixed replay seed.
        with table({"Forest":45,name:15},1) as t:
            t.use("hand","Forest")
            t.use("hand",name)
            resolve(t)
            resolve(t)
            assert t.request["kind"]=="RevealCards" and t.seat==2
            assert t.request["previewCards"][0]["name"]==name
            t.choose("confirm-cards")
            assert t.request["kind"]=="Surveil" and t.seat==1
            t.choose(next(o for o in t.options if o.startswith("scry-bottom:")))
            assert t.own["graveyardCards"][-1]["name"]==name
            assert permanent(t.own,name)["power"]==2
    if name == "Tattermunge Maniac":
        colors = ["R"]  # catalog_hybrid exercises both payments and illegal colors.
    if case in ("SnowSlip","SnowLoot","Bazaar"):
        land="Snow-Covered Island"
        with table({name:12,land:48},1,life=60) as t:
            if case=="Bazaar":
                t.use("hand",name)
            else:
                for i in range(len(colors)):
                    turn=2*i+1
                    main(t,turn)
                    t.use("hand",land)
                t.use("hand",name)
                resolve(t)
                main(t,turn+2)
            before=t.own
            t.use("battlefield",name)
            resolve(t)
            if case=="SnowSlip":
                attack(t,permanent(t.own,name))
                main(t,turn+4)
                assert t.opp["life"]==60-permanent(t.own,name)["power"]
                return
            draw,discard=(2,3) if case=="Bazaar" else (1,1)
            assert permanent(t.own,name)["tapped"]
            assert t.own["libraryCount"]==before["libraryCount"]-draw
            assert t.request["minCount"]==discard and t.request["maxCount"]==discard
            for card in t.own["hand"][:discard]:
                t.choose(key(card))
            t.choose("ok")
            assert t.own["handCount"]==before["handCount"]+draw-discard
            return
    if name=="Temur Tawnyback":
        colors=["G","U","R"]
    x = case == "XEntry"
    if x:
        # Exercise the actual bot, including the all-generic and two-color costs.
        lands = {"Mountain":36} if name=="Shivan Devastator" else (
            {"Forest":18,"Island":18} if name=="Nimbus Swimmer" else {"Forest":36})
        with table({"Island":60},1,life=60,opponent={name:24,**lands},ai=True) as t:
            t.forward(lambda:t.view["turn"]>=13 or any(c["name"]==name for c in t.opp["battlefield"]))
            creature = permanent(t.opp,name)
            assert creature["power"]==creature["toughness"]>0
            assert all(c["name"]!=name for c in t.opp["graveyardCards"])
    if x:
        colors = [color for color in colors if color != "X"] + ["G"]*2
    helper = "Murder" if case=="DeathReturn" else "Memnite"
    with table({name:12,helper:4,"Mana Confluence":44},1,life=60,opponent={"Island":60} if case=="NeedsIsland" else {"Memnite":60}) as t:
        if case=="Cradle":
            main(t,1)
            t.use("hand",helper)
            resolve(t)
            t.use("hand",name)
            t.use("battlefield",name)
            assert t.own["manaPool"]==[0,0,0,0,1,0] and permanent(t.own,name)["tapped"]
            t.choose("undo-mana")
            assert not any(t.own["manaPool"]) and not permanent(t.own,name)["tapped"]
            return
        if case == "Ghoul":
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
            t.choose(key(next(c for c in t.own["hand"] if c["name"]==helper)))
            t.choose("ok")
        for i in range(len(colors)):
            turn = 2*i+(5 if case=="Ghoul" else 1)
            main(t, turn)
            t.use("hand","Mana Confluence")
            if not i and case not in ("Ghoul","DeathReturn"):
                t.use("hand",helper)
                resolve(t)
                if case=="SoloBlock":
                    second(t)
                    for _ in range(2):
                        play_other(t,"Memnite")
                        resolve(t)
                if case in ("Crown","Collapse","FrostTap","DisableBlock") or case=="NoBlock" and len(colors)>1:
                    second(t)
                    play_other(t,"Memnite")
                    if case=="FrostTap":
                        resolve(t)
                        play_other(t,"Memnite")
        main(t,turn)
        pay(t,colors)
        t.use("hand",name)
        if x:
            assert set(t.options) == {"choice:0","choice:1","choice:2","cancel"}
            t.choose("choice:3",reject=True)
            t.choose("choice:2")
        assert t.view["stackItems"][0]["source"]["printingKey"]==KEYS[name]
        resolve(t)
        if case == "Ghoul":
            assert t.request["kind"]=="InputSelectCardsFromList" and "放逐" in t.request["message"]
            assert t.request["minCount"]==0 and t.request["maxCount"]==1
            card = t.own["graveyardCards"][0]
            t.choose(key(card))
            t.choose("ok")
            assert len(t.own["exileCards"])==1 and not t.own["graveyardCards"]
            assert t.own["exileCards"][0]["name"]==helper and permanent(t.own,name)["power"]==1
            return
        if case=="Veil":
            assert not t.view["stackCount"] and t.own["graveyardCards"][-1]["name"]==name
            return
        c=permanent(t.own,name)
        if case=="PhyrexianSlip":
            main(t,turn+2)
            pay(t,"U")
            before=t.own["life"]
            t.use("battlefield",name)
            assert set(t.options)=={"choice:0","choice:1","cancel"} and "生命" in t.options["choice:1"]
            t.choose("cancel")
            assert t.own["life"]==before and t.own["manaPool"][1]==1
            t.use("battlefield",name)
            t.choose("choice:1")
            resolve(t)
            assert t.own["life"]==before-2 and t.own["manaPool"][1]==1
            main(t,turn+4)
            pay(t,"U")
            life=t.own["life"]
            t.use("battlefield",name)
            t.choose("choice:0")
            resolve(t)
            assert t.own["life"]==life and not any(t.own["manaPool"])
            return
        if case in ("FrostTap","DisableBlock"):
            assert t.request["kind"]=="InputSelectTargets"
            target=permanent(t.opp,helper)
            t.choose(key(target))
            resolve(t)
            if case=="FrostTap":
                assert permanent(t.opp,helper)["tapped"]
                main(t,turn+2)
                assert permanent(t.opp,helper)["tapped"]
                main(t,turn+4)
                assert not permanent(t.opp,helper)["tapped"]
            else:
                attack(t,permanent(t.own,helper))
                main(t,turn+2)
                assert t.opp["life"]==59
            return
        if case in ("Connive","OptionalLoot","DoubleLoot"):
            if case=="DoubleLoot":
                main(t,turn+2)
                t.use("hand","Mana Confluence")
                pay(t,"GGGGG")
                t.use("battlefield",name)
            before=t.own["libraryCount"]
            resolve(t)
            paying=t.request["kind"]=="InputConfirm"
            if paying:
                assert case=="OptionalLoot"
                t.choose("yes")
            assert t.request["kind"]=="InputSelectCardsFromList" and t.seat==1
            assert ("ok" in t.options)==(case=="OptionalLoot" and not paying)
            pick=t.own["hand"][-1]
            t.choose(key(pick))
            t.choose("ok")
            assert t.own["graveyardCards"][-1]["name"]==pick["name"]
            assert t.own["libraryCount"]==before-(2 if case=="DoubleLoot" else 1)
            if case=="Connive":
                assert permanent(t.own,name)["power"]==c["power"]+int(pick["name"]!="Mana Confluence")
            return
        if case in ("EndBounce","DeathReturn","BounceSelf"):
            if case=="DeathReturn":
                main(t,turn+2)
                pay(t,"BBG")
                t.use("hand",helper)
                t.choose(key(c))
                resolve(t)
                assert t.view["stackCount"] and any(x["name"]==name for x in t.own["graveyardCards"])
            elif case=="EndBounce":
                t.forward(lambda:t.view["stackCount"]==1)
                assert t.view["turn"]==turn
            else:
                main(t,turn+2)
                t.use("battlefield",name)
            hand=t.own["handCount"]
            resolve(t)
            assert t.own["handCount"]==hand+1 and t.own["hand"][-1]["name"]==name
            assert not any(x["name"]==name for x in t.own["battlefield"])
            return
        if case in ("AttackSurveil","DrainDamage"):
            main(t,turn+2)
            before=t.own["life"]
            attack(t,c)
            if case=="DrainDamage":
                t.forward(lambda:t.view["stackCount"]==1)
                assert t.own["life"]==before
                resolve(t)
                assert t.own["life"]==before+c["power"] and t.opp["life"]==60-c["power"]
            else:
                t.forward(lambda:t.request["kind"]=="Surveil")
                count=t.own["libraryCount"]
                assert not t.frame["views"][1]["players"][0]["libraryCards"]
                keys=[k for k in t.options if k.startswith("scry-bottom:")]
                assert keys
                for k in keys:t.choose(k)
                if len(keys)>1:t.choose("confirm-scry")
                assert t.own["libraryCount"]==count-len(keys)
            return
        if case=="TapIn":
            assert c["tapped"] and not t.view["stackCount"]
            main(t,turn+2)
            assert not permanent(t.own,name)["tapped"]
            return
        if case=="EntryMana":
            resolve(t)
            assert t.own["manaPool"]=={"Priest of Gix":[0,0,3,0,0,0],"Priest of Urabrask":[0,0,0,3,0,0],"Akki Rockspeaker":[0,0,0,1,0,0]}[name]
            return
        if case=="Explore":
            count,hand=t.own["libraryCount"],t.own["handCount"]
            resolve(t)
            assert t.request["kind"]=="RevealCards" and t.seat==2
            top=t.request["previewCards"][0]["name"]
            t.choose("confirm-cards")
            if top=="Mana Confluence":
                assert t.own["handCount"]==hand+1
            else:
                assert t.request["kind"]=="Surveil" and t.seat==1
                t.choose(next(o for o in t.options if o.startswith("scry-bottom:")))
                assert t.own["graveyardCards"][-1]["name"]==top
                assert permanent(t.own,name)["power"]==c["power"]+1
            assert t.own["libraryCount"]==count-1
            return
        if case in ("Loot","LootTap","Rat","Slip","SlipTarget","PingBoth","PreventNext"):
            import re
            if case not in ("Rat","Loot"):
                cost="".join("G"*int(s) if s.isdigit() else s for s in re.findall(r"{([0-9WUBRG]+)}",spec["cost"]))
                for i in range(max(1,len(cost)-len(colors))):
                    main(t,turn+2*(i+1))
                    if len(cost)>len(colors):
                        t.use("hand","Mana Confluence")
                pay(t,cost)
                life=t.own["life"]
                t.use("battlefield",name)
                if case in ("PingBoth","PreventNext","SlipTarget"):
                    assert t.request["kind"]=="InputSelectTargets"
                    t.choose(key(permanent(t.own,helper)) if case=="SlipTarget" else "player:2")
                if "{T}" in spec["cost"]:
                    assert permanent(t.own,name)["tapped"]
            before=t.own["libraryCount"]
            resolve(t)
            if case in ("Rat","Loot","LootTap"):
                who=2 if case=="Rat" else 1
                assert t.request["kind"]=="InputSelectCardsFromList" and t.seat==who
                revealed=t.frame["views"][who-1]["players"][who-1]["hand"]
                assert not t.frame["views"][2-who]["players"][who-1]["hand"]
                assert t.own["libraryCount"]==before-int(who==1)
                t.choose(key(revealed[-1]))
                t.choose("ok")
                owner=(t.own,t.opp)[who-1]
                assert owner["graveyardCards"][-1]["name"]==revealed[-1]["name"]
                assert owner["handCount"]==len(revealed)-1
            elif case=="PingBoth":
                damage=1 if name=="Fireslinger" else 2
                assert t.opp["life"]==60-damage and t.own["life"]==life-(1 if damage==1 else 3)
            elif case=="PreventNext":
                assert t.opp["life"]==60 and not t.view["stackCount"]
            else:
                attacker=permanent(t.own,helper if case=="SlipTarget" else name)
                attack(t,attacker)
                main(t,t.view["turn"]+2)
                assert t.opp["life"]==60-attacker["power"]
            return
        if case in ("MustSwing","NeedsIsland","SoloBlock"):
            if case=="NeedsIsland":
                main(t,turn+2)
                turn+=2
                t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
                assert "attack:"+str(c["id"])+":player:2" not in t.options
                t.forward(lambda:t.seat==2 and t.view["phase"]=="MAIN1" and t.view["turn"]==turn+1)
                play_other(t,"Island")
            if case=="MustSwing":
                t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
                if t.view["turn"]==turn and "ok" in t.options:
                    main(t,turn+2)
                    t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
                assert "ok" not in t.options
                t.choose("ok",reject=True)
            else:
                main(t,turn+2)
            attack(t,c)
            if case=="SoloBlock":
                t.forward(lambda:t.request["kind"]=="InputBlock")
                choices=[o for o in t.options if o.startswith("block:")]
                assert len(choices)==2
                t.choose(choices[0])
                assert "ok" in t.options
                if choices[1] in t.options:
                    t.choose(choices[1])
                    assert "ok" not in t.options
            else:
                t.forward(lambda:t.view["phase"]=="MAIN2")
                assert t.opp["life"]==60-c["power"]
            return
        if x:
            assert (c["power"],c["toughness"])==(2,2)
        main(t,turn+2)
        card=permanent(t.own,name)
        if x:
            amount=4 if name=="Primordial Hydra" else 2
            assert (card["power"],card["toughness"])==(amount,amount)
        elif case=="Crown":
            t.use("hand","Mana Confluence")
            pay(t,"GGG")
            t.use("battlefield",name)
            assert t.request["kind"]=="InputSelectTargets"
            t.choose(key(permanent(t.opp,"Memnite")))
            resolve(t)
            assert permanent(t.opp,"Memnite")["tapped"]
        elif case=="Shift":
            for i, (label,power,tough) in enumerate([("犀牛",4,4),("鸟",2,2),("植物",0,8)]):
                main(t,turn+2+2*i)
                assert permanent(t.own,name)["power"]==1
                pay(t,"G")
                t.use("battlefield",name)
                assert set(t.options)=={"choice:0","choice:1","choice:2","cancel"}
                t.choose("cancel")
                assert not t.view["stackCount"] and t.own["manaPool"][4]==1
                t.use("battlefield",name)
                assert label in t.options[f"choice:{i}"]
                t.choose(f"choice:{i}")
                resolve(t)
                c=permanent(t.own,name)
                assert (c["power"],c["toughness"])==(power,tough)
                assert ["Rhino","Bird","Plant"][i] in c["currentType"]
                assert key(c) not in t.options
        elif case=="ElfMana":
            t.use("battlefield",name)
            expected=2 if name=="Circle of Dreams Druid" else 0 if name.startswith("Rofellos") else 1
            assert t.own["manaPool"]==[0,0,0,0,expected,0]
            assert not t.view["stackCount"] and permanent(t.own,name)["tapped"]
            t.choose("undo-mana")
            assert not permanent(t.own,name)["tapped"] and not any(t.own["manaPool"])
        elif case=="SelfUntap":
            attack(t,card)
            t.forward(lambda:t.view["phase"]=="MAIN2" and t.seat==1)
            assert permanent(t.own,name)["tapped"]
            t.choose(key(card))
            resolve(t)
            assert not permanent(t.own,name)["tapped"]
        elif case in ("Collapse","Vampire","NoBlock"):
            attack(t,card)
            main(t,turn+4)
            if case=="Collapse":
                assert t.own["graveyardCards"][-1]["name"]==name
            else:
                assert permanent(t.own,name)["power"]==c["power"]
                assert t.opp["life"]==60-c["power"]
        else:
            raise AssertionError(case)
