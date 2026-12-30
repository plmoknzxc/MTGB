"""Drive the reviewed triggers via normal two-seat requests, including hidden hands."""
from land_smoke import table, KEYS
from static_smoke import main, permanent

LAND = "Mana Confluence"
HELPERS = {
    "heroic": ("Giant Growth","G"), "instant": ("Giant Growth","G"),
    "blue": ("Flying Men","U"), "anyGreen": ("Llanowar Elves","G"),
    "enemyRed": ("Raging Goblin","R"), "enemyGreen": ("Llanowar Elves","G"),
    "enemyBlue": ("Flying Men","U"), "enemyMulti": ("Watchwolf","WG"),
    "multi": ("Watchwolf","WG"), "big": ("Hill Giant","RGGG"),
    "enchantment": ("Glorious Anthem","WWG"), "nonCreature": ("Bone Saw",""),
    "allNonCreature": ("Bone Saw",""), "hurt": ("Shock","R"),
}
ACTIVATE = {
    "Char-Rumbler":"R", "Wolfsbane, Highland Hero":"GGG", "Half-Elf Monk":"WG",
    "Fencer Clique":"U", "Wayward Soul":"U", "Squall Drifter":"W",
}

def held(t, side, name):
    return next((c for c in t.frame["views"][side-1]["players"][side-1]["hand"]
                 if c["name"] == name), None)

def play(t, side, name):
    assert side == t.seat
    t.choose("card:"+str(held(t,side,name)["id"]))

def target(c):
    return "card:"+str(c["id"])

def seen(t,name,kind=None):
    for view in t.frame["views"]:
        items=[x for x in view["stackItems"] if x["source"]["name"]==name
               and (not kind or x["kind"]==kind)]
        assert items and items[0]["source"]["printingKey"]==KEYS[name], (name,kind,view["phase"])

def advance(t,name,until,prefer=None):
    # Only drive the fixture's requested choices. A changed prompt must fail the replay.
    for _ in range(160):
        if until():return
        kind=t.request["kind"]
        if kind in ("InputPassPriority","InputAttack","InputBlock"):
            choice="ok"
        elif kind=="InputSelectCardsFromList":
            choice=prefer if prefer in t.options else "ok" if "ok" in t.options else next(o["id"] for o in t.request["options"]
                        if o.get("card") and not o.get("selected"))
            prefer=None
        elif kind=="InputSelectTargets":
            choice=prefer if prefer and prefer in t.options else "ok" if "ok" in t.options else next(
                key for key in t.options if key.startswith(("card:","player:")))
            prefer=None
        elif "choice:0" in t.options:
            choice="choice:0"
        elif "yes" in t.options:
            choice="yes"
        else:
            raise AssertionError((name,kind,list(t.options)))
        t.choose(choice)
    raise AssertionError((name,t.view["turn"],t.view["phase"],t.request["kind"]))

def check(name,spec,colors):
    from pipeline_smoke import pay
    ev=spec["target"]
    op,x,y=spec["ops"][0]
    helper,cost=HELPERS.get(ev,("Memnite",""))
    enemy=ev.startswith("enemy")
    setup = "Memnite" if (op in ("buff","add","tap","sacrifice") or ev in ("allAttack","static")) else None
    if ev in ("heroic","enchantment","creature","multi","blue","second"):
        setup=None
    if ev=="ferocious":setup="Gigantosaurus"
    if op=="bottomEnchant":setup="Glorious Anthem"
    if op=="bottomArtifact":setup="Bone Saw"
    needs_helper=ev not in ("static","attack","ferocious","allAttack","begin","upkeep","eachUpkeep","end","spell","entry","activate","hit")
    extra=setup or (helper if needs_helper and not enemy else None)
    if ev=="second":extra="Memnite"
    pool={name:12,LAND:48}
    if extra:
        pool[extra]=12
        pool[LAND]-=12
    if op.startswith("gate"):
        pool["Simic Guildgate"]=18
        pool[LAND]-=18
    other={helper:28,LAND:32} if enemy else {"Memnite":60}
    with table(pool,1,life=150,opponent=other) as t:
        def quiet():
            return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]
        def at(turn):
            return quiet() and t.seat==(1 if turn%2 else 2) and t.view["phase"]=="MAIN1" and t.view["turn"]==turn
        def trigger():
            return any(i["kind"]=="trigger" and i["source"]["name"]==name for i in t.view["stackItems"])
        for turn in range(1,45):
            t.forward(lambda:at(turn))
            if turn%2==0:
                if enemy and held(t,2,LAND):play(t,2,LAND)
                if not enemy and turn==2:
                    play(t,2,"Memnite")
                    t.forward(quiet)
                continue
            gates=sum(c["name"]=="Simic Guildgate" for c in t.own["battlefield"])
            if op.startswith("gate") and gates<2 and held(t,1,"Simic Guildgate"):
                play(t,1,"Simic Guildgate")
                continue
            if held(t,1,LAND):play(t,1,LAND)
            lands=sum(c["name"]==LAND for c in t.own["battlefield"])
            if lands<max(len(colors),len(cost),len(ACTIVATE.get(name,"")),1) or not held(t,1,name):continue
            if enemy and (not held(t,2,helper) or len(t.opp["battlefield"])<len(cost)):continue
            if extra and not held(t,1,extra):continue
            if op.startswith("gate") and gates<2:continue
            if turn<3:continue
            if setup:
                pre={"Glorious Anthem":"WWG","Gigantosaurus":"GGGGG"}.get(setup,"")
                if lands<len(pre):continue
                pay(t,pre)
                play(t,1,setup)
                t.forward(quiet)
                if pre:
                    turn+=2
                    t.forward(lambda:at(turn))
            break
        else:raise AssertionError(("fixture",name))
        pay(t,[x[0] for x in colors])
        play(t,1,name)
        foe=next((target(c) for c in t.opp["battlefield"] if c["creature"]),None)
        friend=target(permanent(t.own,setup)) if setup else None
        preferred=("player:2" if op in ("foeDiscard","burn","foeMill") else
                   foe if op=="tap" else friend)
        advance(t,name,lambda:bool(t.view["stackCount"]),preferred)
        seen(t,name)
        if ev=="spell":
            before=t.opp["handCount"]
            advance(t,name,quiet)
            if op=="foeDiscard":assert t.opp["handCount"]==before-x
            if op=="tap":assert permanent(t.opp,"Memnite")["tapped"]
            if setup and op.startswith("bottom"):assert not any(c["name"]==setup for c in t.own["battlefield"])
            return
        if ev!="entry":
            t.forward(quiet)
            src=permanent(t.own,name)
            assert src["printingKey"]==KEYS[name]
        if ev=="static":
            if op=="team":assert permanent(t.own,setup)["power"]==3
            return
        if ev=="activate":
            main(t,turn+2)
            pay(t,ACTIVATE.get(name,""))
            t.use("battlefield",name)
            advance(t,name,lambda:bool(t.view["stackCount"]),preferred)
            seen(t,name)
            advance(t,name,quiet)
            if op=="tap":assert permanent(t.opp,"Memnite")["tapped"]
            if op=="power":assert permanent(t.own,name)["power"]==src["power"]+x
            if op=="topSelf":assert not any(c["name"]==name for c in t.own["battlefield"])
            return
        if ev in ("attack","hit","allAttack","ferocious"):
            main(t,turn+2)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
        elif needs_helper:
            side=2 if enemy else 1
            t.forward(lambda:at(turn+1 if enemy else turn+2))
            if ev=="second":
                play(t,1,"Memnite")
                t.forward(quiet)
                if not held(t,1,"Memnite"):raise AssertionError("second spell unavailable")
            if enemy:
                for color in cost:
                    c=next(c for c in t.opp["battlefield"] if c["name"]==LAND and not c["tapped"])
                    t.choose(target(c))
                    t.choose(next(k for k,v in t.options.items() if v.endswith("{"+color+"}。")))
            else: pay(t,cost)
            play(t,side,helper)
            if ev in ("heroic","instant","hurt"):t.choose(target(src))
        advance(t,name,trigger,preferred)
        seen(t,name,"trigger")
        advance(t,name,quiet,preferred)
        if ev=="entry" and op=="tap":
            assert permanent(t.opp,"Memnite")["tapped"]
