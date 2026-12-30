"""Rochester regression cases through real two-player SA sessions."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import KEYS, table
from limited_window_checks import resolve
from second_pair_checks import attack
from static_smoke import main, permanent


def ramp(t, colors, start=1, land="Mana Confluence"):
    from pipeline_smoke import pay
    for i in range(len(colors)):
        main(t, start+2*i)
        t.use("hand", land)
    if land=="Mana Confluence":
        pay(t,colors)


def order_top(name, colors):
    shuffle=name in ("Ponder","Omen")
    size=5 if name=="Index" else 3 if shuffle or name=="Halimar Depths" else 4
    for yes in ([False,True] if shuffle else [False]):
        with table({name:12,"Island":24,"Forest":24},1) as t:
            if name!="Halimar Depths":
                ramp(t,colors,land="Island")
            t.use("hand",name)
            resolve(t)
            if size==4:
                resolve(t)
            assert t.request["kind"]=="OrderCards" and t.seat==1
            assert t.request["maxCount"]==t.request["minCount"]==size
            assert "牌库顶" in t.request["message"]
            assert not t.frame["views"][1]["players"][0]["libraryCards"]
            ordered=list(reversed(t.request["options"]))
            for i,o in enumerate(ordered):
                assert "confirm-cards" not in t.options
                t.choose(o["id"])
                assert next(v for v in t.request["options"] if v["id"]==o["id"])["order"]==i+1
            before=t.own["libraryCount"]
            t.choose("confirm-cards")
            if shuffle:
                assert "洗牌" in t.request["message"]
                t.choose("yes" if yes else "no")
            else:
                main(t,t.view["turn"]+2)
            assert t.own["libraryCount"]==before-1
            if not yes:
                assert t.own["hand"][-1]["printingKey"]==ordered[0]["card"]["printingKey"]


def walker(name,colors):
    for ultimate in [False,True]:
        with table({name:12,"Island":48},1) as t:
            ramp(t,colors,land="Island")
            t.use("hand",name)
            resolve(t)
            for turn in ([9,11,13,15] if ultimate else [9]):
                main(t,turn)
                t.use("battlefield",name)
                assert t.request["message"]=="getAbilityToPlay"
                assert ("choice:2" in t.options)==(turn==15)
                if turn==9:
                    t.choose("choice:0")
                    t.choose("cancel")
                    t.use("battlefield",name)
                index=2 if turn==15 else (0 if ultimate else 1)
                label=t.options[f"choice:{index}"]
                assert ("二十张" if index==2 else "磨") in label
                t.choose(f"choice:{index}")
                assert t.request["kind"]=="InputSelectTargets"
                assert ("ok" in t.options)==(index==2)
                a,b=t.own["libraryCount"],t.opp["libraryCount"]
                t.choose("player:2")
                if index==2:
                    assert "player:2" not in t.options
                    t.choose("player:1")
                    t.choose("ok")
                assert t.view["stackItems"][0]["description"]==label
                resolve(t)
                assert a-t.own["libraryCount"]==[1,0,20][index]
                assert b-t.opp["libraryCount"]==[1,10,20][index]
                assert not any(key(c) in t.options for c in t.own["battlefield"] if c["name"]==name)


def choose_cards(t):
    for _ in range(6):
        if t.request["kind"]!="InputSelectCardsFromList":
            return
        for _ in range(t.request["minCount"]):
            t.choose(next(o["id"] for o in t.request["options"] if not o.get("selected") and o["id"].startswith("card:")))
        t.choose("ok")


def hand(name,case,colors):
    with table({name:12,"Mana Confluence":48},1,life=60) as t:
        ramp(t,colors)
        before=[(p["handCount"],p["libraryCount"],p["life"]) for p in (t.own,t.opp)]
        t.use("hand",name)
        if case=="PaidDraw" or name=="Wistful Thinking":
            t.choose("player:2")
        resolve(t)
        choose_cards(t)
        assert t.request["kind"]=="InputPassPriority"
        loss=(3 if name=="Harrowing Journey" else 2) if case=="PaidDraw" else 0
        deltas={"Wistful Thinking":(0,2,0,4),"Unnerve":(0,0,0,2),"Delirium Skeins":(0,0,3,3),
                "Careful Study":(2,0,2,0),"Catalog":(2,0,1,0),"Thoughtflare":(4,0,2,0)}
        da,db,ca,cb=deltas.get(name,(3,0,1,0) if case=="DrawDiscardOwn" else (0,loss,0,0))
        for i,(p,d,c) in enumerate([(t.own,da,ca),(t.opp,db,cb)]):
            h,l,hp=before[i]
            assert (p["handCount"],p["libraryCount"],p["life"])==(h+d-c-int(i==0),l-d,hp-i*loss)


def check(name,spec,colors):
    from pipeline_smoke import pay
    case=spec["target"]
    if case=="OrderTop":
        return order_top(name,colors)
    if case=="JaceMemory":
        return walker(name,colors)
    if case in ("HandLoss","PaidDraw","DrawDiscardOwn"):
        return hand(name,case,colors)
    if case=="QuickenNext":
        with table({name:12,"Divination":4,"Island":44},1) as t:
            ramp(t,["U"]*4,land="Island")
            t.forward(lambda:t.seat==1 and t.view["turn"]==8 and t.view["phase"]=="MAIN1")
            draw=key(next(c for c in t.own["hand"] if c["name"]=="Divination"))
            assert draw not in t.options
            before=t.own["libraryCount"]
            t.use("hand",name)
            resolve(t)
            t.choose("ok")
            assert draw in t.options
            t.choose(draw)
            resolve(t)
            assert t.own["libraryCount"]==before-3
        return
    if case=="Bottle":
        with table({name:12,"Island":48},1) as t:
            ramp(t,colors,land="Island")
            t.use("hand",name)
            resolve(t)
            main(t,3)
            t.use("hand","Island")
            before=t.own["libraryCount"]
            t.use("battlefield",name)
            assert permanent(t.own,name)["tapped"]
            resolve(t)
            assert t.own["life"]==25 and t.own["libraryCount"]==before+1
            assert not any(c["name"]==name for c in t.own["battlefield"])
        return
    if case=="ReanimateOwn":
        with table({name:12,"Memnite":4,"Mana Confluence":44},1,life=60) as t:
            t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList" and t.seat==1)
            t.choose(key(next(c for c in t.own["hand"] if c["name"]=="Memnite")))
            t.choose("ok")
            ramp(t,colors,start=5)
            life=t.own["life"]
            target=key(t.own["graveyardCards"][0])
            t.use("hand",name)
            t.choose(target)
            resolve(t)
            assert permanent(t.own,"Memnite")["power"]==1
            assert t.own["life"]==life+(3 if name=="Emerge from the Cocoon" else 0)
        return
    if case in ("ServantSwitch","ArcticBoost","ThiefDraw","SpyReveal"):
        with table({name:12,"Mana Confluence":48},1,life=60) as t:
            ramp(t,colors)
            t.use("hand",name)
            resolve(t)
            c=permanent(t.own,name)
            main(t,2*len(colors)+1)
            if case in ("ServantSwitch","ArcticBoost"):
                pay(t,["U","U"] if case=="ServantSwitch" else ["W"])
                t.use("battlefield",name)
                if case=="ServantSwitch":
                    assert "+1/-1" in t.options["choice:0"] and "-1/+1" in t.options["choice:1"]
                    t.choose("choice:1")
                    assert "-1/+1" in t.view["stackItems"][0]["description"]
                    resolve(t)
                    assert permanent(t.own,name)["power"]==2
                    t.use("battlefield",name)
                    t.choose("choice:0")
                    resolve(t)
                    assert permanent(t.own,name)["power"]==3
                else:
                    resolve(t)
                    assert "LIFELINK" in permanent(t.own,name)["keywords"]
                    main(t,9)
                    assert "LIFELINK" not in permanent(t.own,name)["keywords"]
                return
            before=t.own["libraryCount"]
            attack(t,c)
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            if case=="SpyReveal":
                assert t.request["kind"]=="RevealCards" and len(t.request["previewCards"])==1
                assert "随机展示" in t.request["message"] and not t.opp["hand"]
                t.choose("confirm-cards")
                assert not t.opp["hand"]
            else:
                assert t.own["libraryCount"]==before-1
        return
    return board(name,case,colors)


def board(name, case, colors):
    from pipeline_smoke import pay
    helper="Elixir of Immortality" if case=="ShellLock" else "Memnite"
    other={"Memnite":24,"Ornithopter":36}
    if case=="ShelterAll":
        other={"Shock":24,"Mountain":36}
    if name in ("Tremble","Yawning Fissure","Simplify"):
        other={"Memnite":15,"Holy Strength":20,"Plains":25}
    with table({name:12,helper:4,"Mana Confluence":44},1,life=60,opponent=other) as t:
        t.use("hand","Mana Confluence")
        if case=="ShellLock":
            pay(t,["U"])
        t.use("hand",helper)
        resolve(t)
        card=permanent(t.own,helper)
        second(t)
        victim="Ornithopter" if name in ("Clip Wings","Run Afoul") else "Memnite"
        if case=="ShelterAll":
            play_other(t,"Mountain")
        elif name in ("Tremble","Yawning Fissure","Simplify"):
            victim="Plains"
            play_other(t,victim)
            if name=="Simplify":
                victim="Holy Strength"
                play_other(t,"Memnite")
                resolve(t)
                play_other(t,victim)
                t.choose(key(permanent(t.opp,"Memnite")))
                resolve(t)
        elif case in ("EdictSingle","EdictEach","AirStomp"):
            play_other(t,victim)
            resolve(t)
            if case=="AirStomp" or name=="Barter in Blood":
                play_other(t,"Ornithopter")
                resolve(t)
        main(t,3)
        for i in range(1,len(colors)):
            main(t,1+2*i)
            t.use("hand","Mana Confluence")
        if case=="ShellLock":
            assert key(card) in t.options
        if case=="RallyUntap":
            attack(t,card)
            assert permanent(t.own,helper)["tapped"]
        if name=="Celestial Flare":
            t.forward(lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose(f"attack:{permanent(t.opp,victim)['id']}:player:1")
            t.choose("ok")
            t.forward(lambda:t.seat==1)
        pay(t,colors)
        t.use("hand",name)
        if case in ("SelfStrike","ExileBurn","ShellLock") or name in ("Indestructible Aura","Shielded Passage"):
            t.choose(key(card))
        elif case=="EdictSingle":
            t.choose("player:2")
        resolve(t)
        if case in ("SelfStrike","ExileBurn"):
            zone="exileCards" if case=="ExileBurn" else "graveyardCards"
            assert any(c["name"]==helper for c in t.own[zone])
        elif case=="AirStomp":
            if name=="Seismic Elemental":
                resolve(t)
            attack(t,card)
            t.forward(lambda:t.request["kind"]=="InputBlock" or t.view["phase"]=="MAIN2")
            assert [k for k in t.options if k.startswith("block:")]==[
                f"block:{permanent(t.opp,'Ornithopter')['id']}:{card['id']}"]
        elif case=="ShellLock":
            main(t,7)
            assert key(permanent(t.own,helper)) not in t.options
        elif case=="RallyUntap":
            c=permanent(t.own,helper)
            pt={"Rallying Roar":(2,2),"War Flare":(3,2),"Rally to Battle":(2,4)}
            assert not c["tapped"] and (c["power"],c["toughness"])==pt[name]
        elif case=="ShelterAll":
            t.choose("ok")
            play_other(t,"Shock")
            t.choose(key(card))
            resolve(t)
            assert permanent(t.own,helper)["power"]==1
        elif case in ("EdictEach","EdictSingle"):
            choose_cards(t)
            assert any(c["name"]==victim for c in t.opp["graveyardCards"])
            assert t.opp["life"]==60-int(name=="Geth's Verdict")
            if name=="Barter in Blood":
                assert not t.opp["battlefield"]
        else:
            raise AssertionError(case)
