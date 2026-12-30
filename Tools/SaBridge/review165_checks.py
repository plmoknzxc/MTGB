"""Drive supplemental card interactions through the two-player SA protocol."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
LAND="Mana Confluence"

def pick(t):
    return next(o["id"] for o in t.request["options"] if o.get("card") and not o.get("selected"))

def settle(t):
    t.forward(lambda: t.request['kind']!='InputPassPriority' or not t.view['stackCount'])

def check(name,spec,colors):
    from pipeline_smoke import pay
    colors=[c[0] if c!="X" else "G" for c in colors]
    helper="Memnite"
    land=name=="Potential Horizon"
    target=name in ("Sparks Ablaze","Penance Stare","Hela's Arcanum")
    if land or name=="Avoided Stairwurm":helper="Forest"
    if name=="Rise from the Nether":helper="Shock"
    pool={name:16,LAND:30,helper:14}
    if name=="Avoided Stairwurm":pool={name:3,LAND:57}
    with table(pool,1,life=100,opponent={"Runeclaw Bear":60}) as t:
        for turn in range(1,47,2):
            main(t,turn)
            if not land and any(c["name"]==LAND for c in t.own["hand"]):t.use("hand",LAND)
            if (land or len(t.own["battlefield"])>=len(colors)+(name in ("Rise from the Nether","Selfless Germinator"))) and any(c["name"]==name for c in t.own["hand"]) and (not target and helper!="Shock" or any(c["name"]==helper for c in t.own["hand"])):break
        else:raise AssertionError(name)
        if target:
            t.use("hand",helper)
            settle(t)
            victim="card:"+str(permanent(t.own,helper)["id"])
            if name=="Penance Stare":
                main(t,turn+2)
                t.forward(lambda:t.request["kind"]=="InputAttack")
                t.choose("attack-all")
                t.choose("ok")
                t.forward(lambda:t.request["kind"]=="InputPassPriority" and t.seat==1)
        elif helper=="Shock":
            pay(t,["R"])
            t.use("hand","Shock")
            t.choose("player:2")
            settle(t)
        if not land:pay(t,colors)
        t.use("hand",name)
        if name=="Hela's Arcanum":
            t.choose("choice:0")
            t.choose(victim)
            t.choose("choice:0")
            t.choose(victim)
            t.choose("choice:2")
            assert set(t.options)=={"ok","cancel"}
            t.choose("ok")
        if name=="Bend Mortal Limits":t.choose("player:2")
        if name in ("Penance Stare","Sparks Ablaze"):t.choose(victim)
        if name=="Salvaged Imitations":
            assert "choice:0" not in t.options
            t.choose("choice:1")
        if not land:
            for v in t.frame["views"]:
                assert v["stackItems"][0]["source"]["printingKey"]==KEYS[name]
        settle(t)
        if name=="Banescale Serpent":
            assert t.options["choice:0"]=="熊"
            t.choose("choice:0")
            settle(t)
        if name=="Boisterous Clique":t.choose("player:2");settle(t)
        if name in ("Boisterous Clique","Bend Mortal Limits","Seed of Hope"):
            assert t.request["kind"]=="InputSelectCardsFromList",t.request["kind"]
            t.choose(pick(t))
            t.choose("ok")
            settle(t)
        if name in ("The Darkhold","Quintorius, Fate Splitter","Oko, Lord of the Fae","Selfless Germinator"):
            if name=="Selfless Germinator":pay(t,["G"])
            t.use("battlefield",name)
            if name!="Selfless Germinator":
                t.choose("choice:"+str({"The Darkhold":0,"Quintorius, Fate Splitter":2,"Oko, Lord of the Fae":1}[name]))
            settle(t)
        if name=="Potential Horizon":
            assert permanent(t.own,name)["tapped"]
            main(t,turn+2)
            t.use("battlefield",name)
            settle(t)
            t.choose(pick(t))
            t.choose("ok")
            settle(t)
        assert not t.view["stackCount"] and t.request["kind"]=="InputPassPriority",t.request["kind"]
        field=t.own["battlefield"]
        def in_zone(zone,title):
            return any(c["name"]==title for c in t.own[zone])
        if name=="Salvaged Imitations":
            generated,=[c for c in field if c["name"]!=LAND]
            assert generated["printingKey"] and generated["manaCost"]
        elif name=="Penance Stare" or name=="Sparks Ablaze":
            assert not in_zone("battlefield",helper)
        elif name=="Hela's Arcanum":
            assert in_zone("graveyardCards",helper)
        elif land:
            assert in_zone("battlefield","Forest") and in_zone("graveyardCards",name)
        elif name=="Rise from the Nether":
            assert permanent(t.own,"Mindless-One Token")["power"]==3
        elif name=="Seed of Hope":
            assert t.own["life"]==101
        elif name=="Bend Mortal Limits":
            assert in_zone("graveyardCards","Runeclaw Bear")
        else:
            card=permanent(t.own,name)
            assert card["printingKey"]==KEYS[name]
            if name=="Boisterous Clique":assert t.opp["exileCount"]==1
            if name=="Gargantos, the Endbringer":assert card["power"]==3
            if name=="Searing Soloist":assert in_zone("battlefield","Aria of Flame")
            if name=="Selfless Germinator":assert in_zone("hand","Seed of Hope")
            if name=="Oko, Lord of the Fae":assert permanent(t.own,"Ox Token")["power"]==2
            if name=="Quintorius, Fate Splitter":
                assert permanent(t.own,"Cadet")["power"]==3
                t.use("battlefield",name)
                t.choose("choice:0")
                settle(t)
                t.choose("card:"+str(card["id"]))
                t.choose("ok")
                settle(t)
                assert t.own["life"]==98
            if name=="The Darkhold":assert card["tapped"]
