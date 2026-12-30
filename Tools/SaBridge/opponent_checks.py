"""Five-seat Rochester continuation. Exercise the actor's real request and the resulting public state."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import table
from limited_window_checks import resolve
from second_pair_checks import attack
from static_smoke import main, permanent

LAND = "Mana Confluence"


def check(name, spec, colors):
    from pipeline_smoke import pay
    case = spec["target"]
    helper = {
        "CatAttach":"Holy Strength", "DeadReturn":"Shock", "RingBlue":"Fugitive Wizard",
        "EndBeast":"Kalonian Tusker", "MultiDryad":"Savannah Lions", "GreenFlash":"Llanowar Elves",
        "StaffBlack":"Typhoid Rats", "EquipCurse":"Bonesplitter", "ColorTeam":"Suntail Hawk",
    }.get(case, "Memnite")
    if case == "ForestWolf":
        from rochester_checks import ramp
        with table({name:12,"Forest":48},1) as t:
            ramp(t, colors, land="Forest")
            t.use("hand",name)
            resolve(t)
            assert sum(c["name"]=="Wolf Token" and c["power"]==2 for c in t.own["battlefield"])==7
        return
    if case=="HandExile":
        from rochester_checks import ramp
        with table({name:12,LAND:48},1,life=60,opponent={"Island":60}) as t:
            ramp(t,colors)
            t.use("hand",name)
            resolve(t)
            resolve(t)
            t.choose("confirm-cards")
            assert t.options=={"ok":"没有符合条件的牌"}
            t.choose("ok")
            assert not t.opp["hand"] and not t.opp["exileCards"]
    enemy = {"Savannah Lions":24,"Island":36} if case=="HandExile" else {"Memnite":60}
    with table({name:12,helper:4,LAND:44},1,life=60,opponent=enemy) as t:
        t.use("hand",LAND)
        if helper=="Memnite":
            t.use("hand",helper)
            resolve(t)
        first = {"RingBlue":"U","EquipCurse":"G","ColorTeam":"W"}.get(case)
        if first:
            pay(t,[first])
            t.use("hand",helper)
            resolve(t)
        second(t)
        if case!="HandExile":
            play_other(t,"Memnite")
            resolve(t)
        turn = 1
        if case in ("EndBeast","ColorTeam","DeadReturn","EquipCurse"):
            turn = 3
        desired = max(turn, len(colors)*2-1)
        for i in range(3,desired+1,2):
            main(t,i)
            t.use("hand",LAND)
        if case=="EndBeast":
            pay(t,["G","G"])
            t.use("hand",helper)
            resolve(t)
            desired+=2
            main(t,desired)
        pay(t,colors)
        t.use("hand",name)
        target = permanent(t.opp,"Memnite") if case!="HandExile" else None
        if case in ("StealCounter","TapAura"):
            t.choose(key(target))
        elif case=="ForceLarge":
            t.choose(key(permanent(t.own,helper)))
        elif case=="SplitThree":
            assert "ok" not in t.options
            t.choose("player:2")
            assert "player:2" not in t.options
            t.choose(key(target))
            t.choose("ok")
            assert t.request["kind"]=="AssignAmount"
            assert t.request["selectionPurpose"]=="genericAmount" and t.request["message"]=="分配 · damage"
            assert [row["amount"] for row in t.request["allocations"]]==[2,1]
            t.choose("amount-sub:0")
            assert "confirm-amount" not in t.options
            t.choose("amount-add:1")
            t.choose("confirm-amount")
        elif case=="TripleTap":
            assert "ok" in t.options
            t.choose(key(permanent(t.own,helper)))
            t.choose(key(target))
            t.choose("ok")
        elif case=="EquipCurse":
            assert key(target) not in t.options
            t.choose(key(permanent(t.own,helper)))
        resolve(t)

        if case=="SmallBlock":
            t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
            t.choose(f"attack:{target['id']}:player:1")
            t.choose("ok")
            t.forward(lambda:t.request["kind"]=="InputBlock")
            assert not any(k.startswith(f"block:{permanent(t.own,name)['id']}:") for k in t.options)
        elif case=="StealCounter":
            assert any(c["id"]==target["id"] and c["power"]==2 for c in t.own["battlefield"])
            attack(t,target)
            main(t,desired+2)
            assert permanent(t.opp,helper)["power"]==2
        elif case=="RingBlue":
            main(t,5)
            pay(t,["G"])
            t.use("battlefield",name)
            assert "佩带" in t.options["choice:1"]
            t.choose("choice:1")
            t.choose(key(permanent(t.own,helper)))
            resolve(t)
            main(t,7)
            assert permanent(t.own,helper)["power"]==2
            pay(t,["U","U"])
            t.use("battlefield",name)
            assert "辟邪" in t.options["choice:0"]
            t.choose("choice:0")
            resolve(t)
            assert "HEXPROOF" in permanent(t.own,helper)["keywords"]
        elif case=="TripleTap":
            assert permanent(t.own,helper)["tapped"] and permanent(t.opp,helper)["tapped"]
        elif case=="AttackTap":
            main(t,7)
            attack(t,permanent(t.own,name))
            resolve(t)
            assert permanent(t.opp,helper)["tapped"]
        elif case=="TapAura":
            resolve(t)
            main(t,7)
            assert permanent(t.opp,helper)["tapped"]
        elif case=="SplitThree":
            assert t.opp["life"]==59 and not t.opp["battlefield"]
        elif case=="EndBeast":
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            assert permanent(t.own,helper)["power"]==4
        elif case in ("MultiDryad","GreenFlash","StaffBlack"):
            if case=="GreenFlash":
                main(t,9)
                t.forward(lambda:t.view["turn"]==10 and t.view["phase"]=="MAIN1" and t.seat==1)
            else:
                main(t,desired+2)
            life=t.own["life"]
            pay(t,[{"MultiDryad":"W","GreenFlash":"G","StaffBlack":"B"}[case]])
            t.use("hand",helper)
            if case!="GreenFlash":
                resolve(t)
            resolve(t)
            if case=="StaffBlack":
                assert t.own["life"]==life
            elif case=="MultiDryad":
                assert permanent(t.own,name)["power"]==2
            else:
                assert permanent(t.own,helper)["power"]==1 and t.view["turn"]==10
        elif case=="CatAttach":
            main(t,9)
            pay(t,["W"])
            t.use("hand",helper)
            t.choose(key(permanent(t.own,name)))
            resolve(t)
            resolve(t)
            assert "贴附" in t.request["message"]
            t.choose("yes")
            assert permanent(t.own,"Cat Token")["power"]==3 and permanent(t.own,name)["power"]==3
        elif case=="EnterTapped":
            t.forward(lambda:t.view["turn"]==4 and t.view["phase"]=="MAIN1" and t.seat==2)
            play_other(t,"Memnite")
            resolve(t)
            assert sum(c["tapped"] for c in t.opp["battlefield"])==1
        elif case=="PermanentLife":
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            assert t.own["life"]==len(t.own["battlefield"])==9
        elif case=="ForceLarge":
            c=permanent(t.own,helper)
            assert c["power"]==8 and "TRAMPLE" in c["keywords"]
            attack(t,c)
            t.forward(lambda:t.request["kind"]=="InputBlock")
            assert "ok" not in t.options and f"block:{target['id']}:{c['id']}" in t.options
        elif case=="IslandSlip":
            main(t,7)
            pay(t,["U","B"])
            t.use("battlefield",name)
            resolve(t)
            attack(t,permanent(t.own,name))
            t.forward(lambda:t.view["phase"]=="MAIN2")
            assert t.opp["life"]==58
        elif case=="HandExile":
            resolve(t)
            assert t.request["kind"]=="RevealCards" and len(t.request["previewCards"])==t.opp["handCount"]
            t.choose("confirm-cards")
            assert not t.opp["hand"] and "ok" not in t.options
            picks=[o for o in t.request["options"] if "card" in o]
            assert picks and all(o["card"]["name"]=="Savannah Lions" for o in picks)
            t.choose(picks[0]["id"])
            t.choose("ok")
            assert not t.opp["hand"] and t.opp["exileCards"][-1]["name"]=="Savannah Lions"
        elif case=="PowerSap":
            assert permanent(t.own,"Saproling Token")["power"]==1
        elif case=="SacRegen":
            t.use("battlefield",name)
            assert key(permanent(t.own,name)) not in t.options
            t.choose(key(permanent(t.own,helper)))
            t.choose("ok")
            assert t.own["graveyardCards"][-1]["name"]==helper
            resolve(t)
        elif case=="ColorTeam":
            assert list(t.options.values())==[c+"色" for c in "白蓝黑红绿"]
            t.choose("choice:3")
            assert "PROTECTION" in permanent(t.own,helper)["grantedKeywords"]
            main(t,5)
            assert "PROTECTION" not in permanent(t.own,helper)["keywords"]
        elif case=="DeadReturn":
            main(t,5)
            t.use("hand",LAND)
            pay(t,["R","B","B"])
            t.use("hand",helper)
            t.choose(key(permanent(t.own,name)))
            resolve(t)
            resolve(t)
            assert "{1}{B}" in t.request["message"]
            t.choose("yes")
            assert permanent(t.own,name)["tapped"]
        elif case=="EquipCurse":
            assert permanent(t.own,name)
            main(t,5)
            assert permanent(t.own,helper)
        else:
            raise AssertionError(case)
