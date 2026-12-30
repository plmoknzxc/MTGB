"""Two-seat checks. Play the printed mode and independently select each hand ability."""
from land_smoke import table, KEYS
from single166_checks import held, seen, target, play, LAND
from static_smoke import permanent


def drive(t, done, prefer=()):
    for _ in range(230):
        if done():
            return
        kind=t.request["kind"]
        options=t.request.get("options",[])
        ids=[o["id"] for o in options if not o.get("selected")]
        pick=next((k for k in prefer if k in ids),None)
        if kind in ("InputPassPriority","InputAttack","InputBlock"):
            pick="ok"
        elif kind=="InputSelectCardsFromList":
            if not pick:
                pick="ok" if "ok" in ids else next(o["id"] for o in options if o.get("card") and not o.get("selected"))
        elif kind=="InputSelectTargets":
            if not pick:
                pick="ok" if "ok" in ids else next(k for k in ids if k.startswith(("card:","player:")))
        elif kind=="OrderAbilities":
            from delve_smoke import submit
            submit(t,[int(k.split(":")[1]) for k in ids if k.startswith("order:")])
            continue
        elif "confirm-cards" in ids:
            pick="confirm-cards"
        elif "yes" in ids:
            pick="yes"
        elif "choice:0" in ids:
            pick="choice:0"
        elif "ok" in ids:
            pick="ok"
        else:
            raise AssertionError((kind, t.options))
        t.choose(pick)
    raise AssertionError((t.view["turn"], t.view["phase"],t.request["kind"],t.options))


def cycle(name,key):
    from casting_variant_checks import cycle as ordinary
    if key.startswith("Cycling:"):
        return ordinary(name,dict(cycling=key.split(":")[1],search=False))
    from search_smoke import candidates
    _,kind,cost,*_=key.split(":")
    land={"Basic":"Mountain" if "R" in cost else "Swamp"}.get(kind,kind)
    with table({name:12,land:48},1) as t:
        for i in range(sum(int(v) if v.isdigit() else 1 for v in cost.split())):
            drive(t,lambda:t.view["turn"]==i*2+1 and t.view["phase"]=="MAIN1")
            t.use("hand",land)
        before=t.own
        t.use("hand",name)
        pick,=[o for o in t.request["options"] if o.get("faceKind")=="activation"]
        assert "循环" in pick["label"]
        t.choose(pick["id"])
        seen(t,name,"ability")
        drive(t,lambda:t.request["kind"]=="InputSelectCardsFromList")
        cards=candidates(t)
        assert {o["card"]["name"] for o in cards}=={land}
        t.choose(cards[0]["id"])
        t.choose("ok")
        assert t.request["kind"]=="RevealCards" and t.request["previewCards"][0]["name"]==land
        t.choose("confirm-cards")
        drive(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
        assert len(t.own["hand"])==len(before["hand"]) and t.own["graveyard"]==[name]


def check(name,spec,colors):
    from pipeline_smoke import pay
    for key in spec["keys"]:
        if key.startswith(("Cycling:","TypeCycling:")):
            cycle(name,key)
    ev=spec["target"]
    crew=ev=="Crew"
    ops=spec["ops"]
    if crew:
        ev,need,_=ops[0]
        ops=ops[1:]
    op,x,y=ops[0]
    yard=op in ("return","reanimate","exileGY","retrieve","retrieveSpell","exileCard","bottomCard")
    helper="Memnite"
    if yard:helper="Lull" if op=="retrieveSpell" else "Bloated Toad"
    if ev=="multi":helper="Watchwolf"
    if op=="exile":helper="Glorious Anthem"
    if ev=="black" or name=="Krosan Constrictor":helper="Walking Corpse"
    if ev=="aura" and op!="control":helper="Gigantosaurus"
    if op=="convoke":helper="Runeclaw Bear"
    if crew:helper="Gigantosaurus"
    extra=helper!="Memnite" or ev=="artifact" or op in ("add","buff","bounce","destroyArtifact","tap","remove","group","fog")
    other={"Memnite":60} if op not in ("remove","tap","destroyArtifact") else {"Memnite":24,"Swamp":36}
    if op=="remove":other={"Kobolds of Kher Keep":60}
    pool={name:14,LAND:46}
    if extra:
        pool[helper]=14
        pool[LAND]-=14
    cost=[c for tok in spec.get("cost","").split() for c in ("G"*int(tok) if tok.isdigit() else tok if tok in "WUBRG" else "")]
    hcost={"Watchwolf":"WG","Runeclaw Bear":"GG","Walking Corpse":"BG","Gigantosaurus":"GGGGG","Glorious Anthem":"WWG"}.get(helper,"")
    if yard:hcost="GG"
    with table(pool,1,life=150,opponent=other) as t:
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
                    if held(t,2,"Swamp"):play(t,2,"Swamp")
                    if held(t,2,"Memnite"):play(t,2,"Memnite");drive(t,quiet)
                    if op=="remove":play(t,2,"Kobolds of Kher Keep");drive(t,quiet)
                continue
            if held(t,1,LAND):play(t,1,LAND)
            if turn<3 or not held(t,1,name) or extra and not held(t,1,helper):continue
            if len(t.own["battlefield"])<max(len(colors),len(cost),len(hcost),1):continue
            if extra and ev not in ("artifact","black","multi"):
                pay(t,hcost)
                play(t,1,helper)
                if yard:
                    t.choose(next(o["id"] for o in t.request["options"] if o.get("faceKind")=="activation"))
                drive(t,quiet)
                if hcost:
                    turn+=2
                    drive(t,lambda:at(turn))
            break
        else:raise AssertionError("opening")
        friend=next((target(c) for c in t.own["battlefield"] if c["name"]==helper),None)
        foe=next((target(c) for c in t.opp["battlefield"] if c["name"]==("Swamp" if name=="Rishadan Dockhand" else "Memnite")),None)
        pref=[foe,friend] if op in ("tap","remove","destroyArtifact","bounce") else [friend,foe]
        if op in ("burn","foeMill","foeDiscard"):pref=["player:2"]
        pay(t,colors)
        play(t,1,name)
        if t.request["kind"]=="dialog" and any(o.get("faceKind")=="activation" for o in t.request["options"]):
            t.choose(next(o["id"] for o in t.request["options"] if o.get("faceKind")!="activation" and o["id"]!="cancel"))
        drive(t,lambda:bool(t.view["stackCount"]),pref)
        seen(t,name)
        if ev=="entry":
            drive(t,trigger,pref)
            seen(t,name,"trigger")
        drive(t,quiet,pref)
        if ev=="spell":
            assert name in t.own["graveyard"]
            return
        src=permanent(t.own,name)
        assert src["printingKey"]==KEYS[name]
        if crew:
            t.use("battlefield",name)
            drive(t,lambda:bool(t.view["stackCount"]),[friend])
            seen(t,name,"ability")
            drive(t,quiet)
            assert permanent(t.own,name)["creature"]
            return
        if op=="flame":
            drive(t,lambda:at(turn+2))
            pay(t,cost)
            t.use("battlefield",name)
            drive(t,lambda:bool(t.view["stackCount"]))
            seen(t,name,"ability")
            drive(t,quiet)
            assert permanent(t.own,helper)["power"]==10+x
            return
        if ev in ("entry","aura","static"):return
        if ev in ("attack","hit","activate","black","enemySpell"):
            drive(t,lambda:at(turn+(1 if ev=="enemySpell" else 2)))
        if ev=="activate":
            if any(k.startswith("Echo:") for k in spec["keys"]):
                drive(t,lambda:at(turn+4))
            pay(t,cost)
            t.use("battlefield",name)
            drive(t,lambda:bool(t.view["stackCount"]),pref)
            seen(t,name,"ability")
            drive(t,quiet,pref)
            if op=="power":assert permanent(t.own,name)["power"]==src["power"]+x
            return
        if ev in ("attack","hit"):
            drive(t,lambda:t.request["kind"]=="InputAttack")
            t.choose("attack-all");t.choose("ok")
        if ev in ("black","artifact","enemySpell","multi"):
            if ev=="multi":drive(t,lambda:at(turn+2))
            if ev=="artifact":drive(t,lambda:quiet() and t.seat==1)
            pay(t,hcost)
            play(t,t.seat,helper)
        drive(t,trigger,pref)
        seen(t,name,"trigger")
        drive(t,quiet,pref)
