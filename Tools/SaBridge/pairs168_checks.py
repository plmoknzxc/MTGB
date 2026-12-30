"""Replay the reviewed keyword combinations. Use real seats and card ids rather than internal commands."""
from land_smoke import table, KEYS
from single166_checks import held, seen, target, play, LAND
from static_smoke import permanent
from pairs167_checks import drive, cycle


def check(name,spec,colors):
    from pipeline_smoke import pay
    i=spec["ops"][-1][1]
    if spec["target"] in ("Morph","Foretell"):
        from alternatives101_checks import check as timing
        timing(name,spec,colors)
    if spec["target"]=="Ninjutsu":
        from actions103_checks import check as hand
        hand(name,spec,colors)
    for key in spec["keys"]:
        if key.startswith(("Cycling:","TypeCycling:")):
            cycle(name,key)
    if i in (80,100):splice(name)
    if i==40:
        colors="RWB"  # Three two-brid symbols, each paid with the matching color.
    helper="Gigantosaurus" if i in (8,45,65,84,169,170,177,182,64,5) else "Memnite"
    hcost="GGGGG" if helper=="Gigantosaurus" else ""
    cost=[c for tok in spec.get("cost","").split() for c in ("G"*int(tok) if tok.isdigit() else tok if tok in "WUBRG" else "")]
    with table({name:14,LAND:32,helper:14},1,life=150,opponent={"Memnite":60}) as t:
        def quiet():
            return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]
        def at(turn):
            return quiet() and t.view["turn"]==turn and t.view["phase"]=="MAIN1" and t.seat==(1 if turn%2 else 2)
        def trigger():
            return any(s["kind"]=="trigger" and s["source"]["name"]==name for s in t.view["stackItems"])
        for turn in range(1,46):
            drive(t,lambda:at(turn))
            if turn%2==0:
                if turn==2:
                    play(t,2,"Memnite");drive(t,quiet)
                continue
            if held(t,1,LAND):play(t,1,LAND)
            if turn<3 or not held(t,1,name) or not held(t,1,helper):continue
            if len(t.own["battlefield"])<max(len(colors),len(cost),len(hcost),1):continue
            pay(t,hcost)
            play(t,1,helper)
            drive(t,quiet)
            if hcost:
                turn+=2
                drive(t,lambda:at(turn))
            break
        else:raise AssertionError("opening")
        friend=target(permanent(t.own,helper))
        foe=target(permanent(t.opp,"Memnite"))
        pref=[friend,foe] if i in (3,5,10,36,40,64,65,84,114,146,218,227) else [foe,friend]
        if i in (48,69,80,102,103):pref=["player:2"]
        if i in (65,84):
            drive(t,lambda:t.request["kind"]=="InputAttack")
            t.choose("attack-all");t.choose("ok")
            drive(t,lambda:quiet() and t.seat==1)
        pay(t,colors)
        play(t,1,name)
        if t.request["kind"]=="dialog" and any(o.get("faceKind")=="activation" for o in t.request["options"]):
            t.choose(next(o["id"] for o in t.request["options"] if o.get("faceKind")!="activation" and o["id"]!="cancel"))
        drive(t,lambda:bool(t.view["stackCount"]),pref)
        seen(t,name)
        if i==37:
            drive(t,lambda:t.request["kind"]=="Surveil")
            t.choose(next(k for k in t.options if k.startswith("scry-bottom:")))
        if i==23:
            drive(t,lambda:t.request["kind"]=="OrderCards")
            order=list(t.options)
            assert len(order)==4
            for card in reversed(order):
                t.choose(card)
            t.choose("confirm-cards")
        drive(t,quiet,pref)
        if 61<=i<=107:
            assert name in t.own["graveyard"]
            return
        if i in (14,55):return
        src=permanent(t.own,name)
        assert src["printingKey"]==KEYS[name]
        if 114<=i<=160 or spec["target"]=="Crew":
            drive(t,lambda:at(turn+2))
            if spec["target"]!="Crew":pay(t,cost)
            else:pref=[friend]
            t.use("battlefield",name)
            drive(t,lambda:bool(t.view["stackCount"]),pref)
            seen(t,name,"ability")
            drive(t,quiet,pref)
            if spec["target"]=="Crew":
                assert permanent(t.own,name)["creature"]
            else:return
        if 168<=i<=182 or 190<=i<=196:
            if spec["target"]!="Crew":drive(t,lambda:at(turn+2))
            drive(t,lambda:t.request["kind"]=="InputAttack")
            t.choose(f"attack:{src['id']}:player:2" if i==176 else "attack-all");t.choose("ok")
            drive(t,trigger,pref)
            seen(t,name,"trigger")
            drive(t,quiet,pref)


def splice(name):
    from equipment_smoke import key
    from static_smoke import main
    ritual="Desperate Ritual"
    with table({"Mountain":29,name:11,ritual:10,"Ornithopter":10},1) as t:
        for turn in range(1,48,2):
            main(t,turn)
            if held(t,1,"Mountain"):t.use("hand","Mountain")
            if all(held(t,1,n) for n in [name,ritual,"Ornithopter"]) and len(t.own["battlefield"])>=4:break
        else:raise AssertionError(name)
        t.use("hand","Ornithopter")
        main(t,turn)
        host=permanent(t.own,"Ornithopter")
        extra=next(c for c in t.own["hand"] if c["name"]==name)
        t.use("hand",ritual)
        assert "通联古咒" in t.request["message"]
        t.choose(key(extra));t.choose("ok")
        assert t.request["kind"]=="InputSelectTargets"
        t.choose("player:2" if name=="Glacial Ray" else key(host))
        t.choose("ok")
        assert t.seat==2 and key(extra) not in t.options
        t.choose("confirm-cards")
        main(t,turn)
        assert any(c["id"]==extra["id"] for c in t.own["hand"])
        if name=="Glacial Ray":assert t.opp["life"]==18
        else:assert not any(c["id"]==host["id"] for c in t.own["battlefield"])
