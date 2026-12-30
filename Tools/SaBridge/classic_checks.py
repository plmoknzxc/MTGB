"""Exercise paired-seat Limited decisions using the production worker protocol."""
from delve_smoke import submit
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import table
from limited_window_checks import resolve
from second_pair_checks import attack
from static_smoke import main, permanent

LAND = "Mana Confluence"
BODY = "Memnite"
STAFF = {"StaffBlue": ("Fugitive Wizard", "U"), "StaffWhite": ("Eager Cadet", "W"),
         "StaffGreen": ("Llanowar Elves", "G"), "StaffRed": ("Raging Goblin", "R")}


def count(player, name, zone="battlefield"):
    return sum(c["name"] == name for c in player[zone])


def pick(t, *keys):
    for k in keys:
        t.choose(k)
    t.choose("ok")


def defend(t, blocker=None):
    t.forward(lambda: t.request["kind"] == "InputAttack" and t.seat == 2)
    attacker = permanent(t.opp, BODY)["id"]
    pick(t, f"attack:{attacker}:player:1")
    if blocker:
        t.forward(lambda: t.request["kind"] == "InputBlock")
        pick(t, f"block:{blocker['id']}:{attacker}")


def apostle(n):
    with table({n:36, "Swamp":23, "Havoc Demon":1}, 1) as t:
        for turn in range(1, 14, 2):
            main(t, turn)
            if count(t.own, "Swamp", "hand"):
                t.use("hand", "Swamp")
            if count(t.own, n) == 6:
                break
            for _ in range(min(count(t.own, "Swamp"), count(t.own, n, "hand"), 6-count(t.own,n))):
                t.use("hand", n)
                resolve(t)
        assert count(t.own,n) == 6
        t.use("battlefield", n)
        pick(t, *(key(c) for c in t.own["battlefield"] if c["name"] == n))
        resolve(t)
        assert count(t.own, n, "graveyardCards") == 6
        pick(t, next(iter(t.options)))
        assert count(t.own, "Havoc Demon") == 1


def odric(n):
    with table({n:12, BODY:24, "Plains":24}, 1, opponent={BODY:60}) as t:
        for turn in (1,3,5,7):
            main(t,turn)
            t.use("hand","Plains")
            while count(t.own,BODY)<3 and count(t.own,BODY,"hand"):
                t.use("hand",BODY)
                resolve(t)
            if turn==1:
                second(t)
                play_other(t,BODY)
                resolve(t)
        t.use("hand",n)
        resolve(t)
        main(t,9)
        t.forward(lambda:t.request["kind"]=="InputAttack")
        pick(t,"attack-all")
        t.forward(lambda:t.request["kind"]=="InputBlock")
        assert t.seat==1 and len([k for k in t.options if k.startswith("block:")])==4
        blocker=permanent(t.opp,BODY)["id"]
        attacker=permanent(t.own,BODY)["id"]
        t.choose(f"block:{blocker}:{attacker}")
        # Only the seat deciding blocks sees the tentative assignment.
        assert permanent(t.opp,BODY)["blockedAttackerIds"]==[attacker]
        assert not permanent(t.frame["views"][1]["players"][1],BODY)["blocking"]
        t.choose("ok")
        main(t,11)
        assert t.opp["life"]==15


def additional_trigger(n, k):
    from pipeline_smoke import pay
    if k=="GhoulBack":
        with table({n:12,"Shock":4,LAND:20,"Swamp":24},1,life=60) as t:
            for turn in (1,3,5,7,9):
                main(t,turn)
                t.use("hand",LAND if turn==1 else "Swamp")
            t.use("hand",n)
            resolve(t)
            main(t,11)
            pay(t,["R"])
            t.use("hand","Shock")
            t.choose(key(permanent(t.own,n)))
            resolve(t)
            before=count(t.own,n,"hand")
            t.use("hand","Swamp")
            resolve(t)
            assert t.request["kind"]=="InputConfirm" and "坟墓场" in t.request["message"]
            t.choose("yes")
            assert count(t.own,n,"hand")==before+1 and not count(t.own,n,"graveyardCards")
    elif k=="Wurm":
        with table({n:12,"Blossoming Sands":4,LAND:44},1,life=60) as t:
            for turn in (1,3):
                main(t,turn)
                t.use("hand",LAND)
            main(t,5)
            t.use("hand","Blossoming Sands")
            resolve(t)
            pay(t,["G","G"])
            t.use("hand",n)
            resolve(t)
            # One life gained, despite the two life paid afterwards.
            assert permanent(t.own,n)["power"]==3
    elif k=="Witch":
        with table({n:12,BODY:4,LAND:44},1,life=60,opponent={"Island":30,"Unsummon":30}) as t:
            t.use("hand",LAND)
            t.use("hand",BODY)
            resolve(t)
            second(t)
            play_other(t,"Island")
            for turn in (3,5):
                main(t,turn)
                t.use("hand",LAND)
            pay(t,["G"]*3)
            t.use("hand",n)
            resolve(t)
            t.choose("ok")
            play_other(t,"Unsummon")
            assert key(permanent(t.own,n)) not in t.options
            t.choose(key(permanent(t.own,BODY)))
            resolve(t)
            assert permanent(t.own,n)["power"]==4 and t.view["stackCount"]==1


def check(n, spec, colors):
    from pipeline_smoke import pay
    k = spec["target"]
    additional_trigger(n,k)
    if k == "Apostle":
        return apostle(n)
    helper = STAFF[k][0] if k in STAFF else "Shock" if k in ("GhoulBack", "Newt") else BODY
    pool = {n:12, helper:4, LAND:44}
    if k=="FlyerCost":
        pool={n:20,LAND:40}
        helper=None
    turn = max(3, 2*len(colors)-1)
    with table(pool, 1, life=60, opponent={BODY:60}) as t:
        t.use("hand", LAND)
        if helper == BODY:
            t.use("hand", BODY)
            resolve(t)
        second(t)
        play_other(t, BODY)
        resolve(t)
        for step in range(3, turn+1, 2):
            main(t, step)
            t.use("hand", LAND)
        enemy = key(permanent(t.opp, BODY))
        own = key(permanent(t.own, BODY)) if helper == BODY else None
        if k=="PreventSource":
            defend(t)
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputPassPriority")
        pay(t, colors)
        t.use("hand", n)
        if k in ("DeathMana", "Slag", "Execute"):
            t.choose(enemy)
        elif k in ("Sleep", "Fury", "HalfMill"):
            t.choose("player:2")
        elif k == "Haven":
            t.choose(key(permanent(t.own, LAND)))
        elif k == "Bless":
            t.choose(own)
        elif k == "Fight":
            assert enemy not in t.options
            t.choose(own)
            assert own not in t.options
            t.choose(enemy)
        elif k == "WildGuess":
            pick(t, next(iter(t.options)))
        elif k == "Fortify":
            t.choose("choice:0")
        size, life = t.opp["libraryCount"], t.own["life"]
        yard=len(t.opp["graveyardCards"])
        resolve(t)
        if k == "Falcon":
            main(t,5)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            assert f"attack:{permanent(t.own,n)['id']}:player:2" not in t.options
            assert f"attack:{permanent(t.own,BODY)['id']}:player:2" in t.options
        elif k in ("DeathMana", "Slag", "Execute", "Fury", "Fight"):
            assert count(t.opp, BODY, "graveyardCards")==yard+1
            if k=="DeathMana":
                assert t.own["manaPool"][2]==3
            if k=="Fury":
                assert t.opp["life"]==56
            if k=="Fight":
                assert count(t.own, BODY, "graveyardCards")==1
        elif k=="Haven":
            resolve(t)
            assert t.own["life"]==life+2
            main(t,7)
            t.use("battlefield",LAND)
            t.choose("choice:0")
            assert t.view["stackCount"]==0
            t.choose("choice:1")
            assert t.own["manaPool"][:2]==[1,1]
        elif k=="HalfMill":
            assert count(t.opp,BODY,"graveyardCards")==yard+size//2
        elif k=="Specter":
            main(t,9)
            attack(t,permanent(t.own,n))
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            t.choose("confirm-cards")
            assert all(o["card"]["zone"]=="Hand" for o in t.request["options"] if "card" in o)
            pick(t,t.request["options"][0]["id"])
            assert len(t.opp["exileCards"])==59
        elif k=="Reckon":
            defend(t)
            resolve(t)
            assert t.opp["life"]==59
        elif k=="Gnaw":
            main(t,5)
            pay(t,["B","G"])
            t.use("battlefield",n)
            t.choose("player:2")
            pick(t,own)
            resolve(t)
            assert t.opp["life"]==59 and t.own["life"]==life-1 and count(t.own,BODY)==0
        elif k in ("RingBlack","RingWhite"):
            main(t,5)
            pay(t,["G"])
            t.use("battlefield",n)
            if k=="RingBlack":
                t.choose("choice:1")
            t.choose(own)
            resolve(t)
            assert permanent(t.own,n)["attachedToId"]==permanent(t.own,BODY)["id"]
        elif k=="VoidStalker":
            main(t,5)
            t.use("hand",LAND)
            pay(t,["U","G","G"])
            t.use("battlefield",n)
            t.choose(enemy)
            old = t.opp["libraryCount"]
            resolve(t)
            assert not count(t.own,n) and not count(t.opp,BODY) and t.opp["libraryCount"]==old+1
        elif k=="Captain":
            resolve(t)
            assert sum(c["name"]=="Soldier Token" and c["power"]==2 for c in t.own["battlefield"])==3
        elif k=="InvokeAngel":
            pick(t,own)
            assert permanent(t.own,BODY)["tapped"] and permanent(t.own,"Angel Token")["power"]==4
        elif k=="FlyerCost":
            main(t,7)
            pay(t,["U","G"])
            t.use("hand",n)
            resolve(t)
            assert count(t.own,n)==2
        elif k=="Bless":
            main(t,5)
            pay(t,["W"])
            t.use("battlefield",n)
            resolve(t)
            assert permanent(t.own,BODY)["power"]==2
        elif k=="Primadox":
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            assert enemy not in t.options
            pick(t,own)
            assert not count(t.own,BODY) and count(t.own,BODY,"hand")
        elif k=="Benediction":
            attack(t,permanent(t.own,BODY))
            submit(t,[1,2])
            t.choose(enemy)
            resolve(t)
            t.choose("yes")
            resolve(t)
            assert permanent(t.opp,BODY)["tapped"] and permanent(t.own,BODY)["power"]==2
        elif k=="ManaSliver":
            main(t,5)
            t.use("battlefield",n)
            t.color("B")
            assert t.own["manaPool"][2]==1
        elif k=="Sleep":
            main(t,9)
            assert permanent(t.opp,BODY)["tapped"]
        elif k=="Giant":
            t.choose(enemy)
            resolve(t)
            t.choose("yes")
            assert not count(t.opp,BODY)
        elif k=="Clone":
            t.choose("yes")
            assert set(t.options)=={own,enemy}
            pick(t,enemy)
            assert count(t.own,BODY)==2
        elif k=="Wall":
            defend(t,permanent(t.own,n))
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            main(t,9)
            assert permanent(t.opp,BODY)["tapped"]
        elif k in ("GhoulBack","Newt"):
            main(t,turn+2)
            pay(t,["R"])
            t.use("hand","Shock")
            t.choose(key(permanent(t.own,n)))
            resolve(t)
            assert count(t.own,n,"graveyardCards")==1
            if k=="Newt":
                resolve(t)
                assert not count(t.opp,BODY) and count(t.opp,BODY,"graveyardCards")>yard
        elif k=="Boar":
            main(t,5)
            pay(t,["R"])
            t.use("battlefield",n)
            resolve(t)
            assert any("HASTE" in str(x) or "敏捷" in str(x) for x in permanent(t.own,n)["keywords"])
        elif k=="Birth":
            t.choose("choice:0")
            assert count(t.own,"Elemental Token")==2
        elif k=="Hauler":
            defend(t,permanent(t.own,BODY))
            main(t,5)
            t.use("hand",LAND)
            pay(t,["B","G","G"])
            t.use("battlefield",n)
            t.choose(key(next(c for c in t.own["graveyardCards"] if c["name"]==BODY)))
            resolve(t)
            assert not count(t.own,n) and count(t.own,BODY,"hand")
        elif k=="Maulhorn":
            main(t,9)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            assert "ok" not in t.options
            t.choose(f"attack:{permanent(t.own,n)['id']}:player:2")
            assert "ok" in t.options
        elif k=="WildGuess":
            assert len(t.own["graveyardCards"])==2 and t.own["libraryCount"]==size-2
        elif k=="Fortify":
            assert permanent(t.own,BODY)["power"]==3
        elif k=="Clay":
            assert set(t.options)=={"choice:0","choice:1","choice:2"}
            t.choose("choice:0")
            assert permanent(t.own,n)["power"]==3
        elif k=="Odric":
            main(t,9)
            attack(t,permanent(t.own,n))
            t.forward(lambda:t.request["kind"]=="InputBlock")
            assert t.seat==2
            odric(n)
        elif k=="Garruk":
            t.use("battlefield",n)
            assert set(t.options)=={"choice:0","choice:1","cancel"}
            t.choose("choice:0")
            resolve(t)
            assert len(t.request["previewCards"])==5
            t.choose("confirm-cards")
            assert t.request["kind"]=="OrderCards"
            for o in list(t.options):
                t.choose(o)
            t.choose("confirm-cards")
            assert key(permanent(t.own,n)) not in t.options
            for step in (13,15):
                main(t,step)
                t.use("battlefield",n)
                t.choose("choice:0")
                resolve(t)
                if "confirm-cards" in t.options:
                    t.choose("confirm-cards")
                if t.request["kind"]=="OrderCards":
                    for o in list(t.options):
                        t.choose(o)
                    t.choose("confirm-cards")
            main(t,17)
            t.use("battlefield", n)
            t.choose("choice:2")
            resolve(t)
            assert not count(t.own,n)
            t.use("hand",BODY)
            resolve(t)
            assert "徽记" in t.request["message"]
            t.choose("yes")
            pick(t, next(o["id"] for o in t.request["options"] if "card" in o))
            assert count(t.own,BODY)==2 and t.view["stackCount"]==1
            resolve(t)
            assert count(t.own,BODY)==3
        elif k=="Witch":
            assert permanent(t.own,n)["power"]==3 and permanent(t.own,n)["keywords"]
        elif k=="Krenko":
            main(t,9)
            t.use("battlefield",n)
            resolve(t)
            assert count(t.own,"Goblin Token")==1
        elif k=="Clock":
            main(t,9)
            t.use("battlefield",n)
            clock=key(permanent(t.own,n))
            t.choose(clock)
            t.choose(own)
            assert "ok" not in t.options
            pick(t,clock)
            resolve(t)
            assert permanent(t.own,BODY)["tapped"] and not permanent(t.own,n)["tapped"]
        elif k=="Court":
            main(t,7)
            t.use("battlefield",n)
            assert "阻挡" in t.options["choice:1"]
            t.choose("choice:0")
            t.choose(own)
            resolve(t)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            assert "ok" not in t.options
        elif k=="Shade":
            resolve(t)
            t.choose("yes")
            main(t,9)
            pay(t,["B"])
            t.use("battlefield",n)
            resolve(t)
            assert permanent(t.own,n)["power"]==2
        elif k=="Raider":
            main(t,7)
            attack(t,permanent(t.own,n))
            t.forward(lambda:t.view["stackCount"])
            resolve(t)
            t.choose("yes")
            before=len(t.own["hand"])
            pick(t,next(iter(t.options)))
            assert len(t.own["hand"])==before and len(t.own["graveyardCards"])==1
        elif k=="Wurm":
            assert permanent(t.own,n)["power"]==2
        elif k=="Wishes":
            main(t,11)
            pay(t,["G"]*5)
            t.use("battlefield",n)
            resolve(t)
            before=len(t.own["hand"])
            pick(t,next(o["id"] for o in t.request["options"] if "card" in o))
            assert len(t.own["hand"])==before+1
        elif k in STAFF:
            main(t,7)
            pay(t,[STAFF[k][1]])
            t.use("hand",helper)
            resolve(t)
            resolve(t)
            assert t.own["life"]==life
        elif k=="PreventSource":
            pick(t,enemy)
            main(t,5)
            assert t.own["life"]==life
        elif k=="Seraph":
            defend(t,permanent(t.own,n))
            main(t,9)
            assert count(t.own,n)==1 and not count(t.opp,BODY)
        else:
            raise AssertionError(k)
