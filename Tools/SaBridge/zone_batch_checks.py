"""Exercise the source, target request and resolution in both seat views."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import KEYS, table
from static_smoke import main, permanent


def resolve_event(t,name,spec,source,dest,side):
    from pipeline_smoke import check_result, check_extended
    mode,aim=spec["target"].split("/")
    t.forward(lambda:t.request["kind"]=="InputSelectTargets" or
              any(x["kind"]=="trigger" and x["source"]["name"]==name for x in t.view["stackItems"]))
    player=aim in ("seats","any","opponent")
    if t.request["kind"]=="InputSelectTargets":
        r=t.request
        assert r["abilityKind"]=="trigger" and r["abilityText"]==spec["trigger"]
        assert r["sourceCardId"]==source["id"] and t.seat==1
        t.choose("cancel",reject=True)
        t.choose("card:999999",reject=True)
        t.choose("player:2" if player else key(dest))
    for view in t.frame["views"]:
        item,=view["stackItems"]
        assert item["kind"]=="trigger" and item["source"]["id"]==source["id"]
        assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name]
    # The same mandatory target and post-resolution checks apply after any event.
    effect=dict(spec,event="target_enter")
    if player:
        effect["ops"]=[["DealDamage",spec["ops"][0][1],0]]
        return check_extended(t,name,effect,True)
    if aim not in ("self","new"):
        return check_result(t,name,effect,side,dest,None)
    assert not item["targets"]
    old=[c["life"] for c in t.view["players"]]
    power,tough=dest.get("power"),dest.get("toughness")
    keywords=set(dest["keywords"])
    for op,x,y in spec["ops"]:
        if op=="controller":
            old[side]-=x
        elif op in ("Pump","PutCounter"):
            power+=x
            tough+=y
        else:
            keywords.add(op.upper().replace(" ","_"))
    t.forward(lambda:not t.view["stackCount"])
    for view in t.frame["views"]:
        assert [c["life"] for c in view["players"]]==old
        after,=[c for c in view["players"][0]["battlefield"] if c["id"]==dest["id"]]
        assert (after.get("power"),after.get("toughness"),set(after["keywords"]))==(power,tough,keywords)


def check(name,spec,colors):
    from pipeline_smoke import pay
    mode,aim=spec["target"].split("/")
    leave=mode.startswith("death") or mode in ("lostLandOrCreature","leave")
    attack=mode in ("attack","battalion")
    own_entry=mode in ("enchant","artifact","human","kithkin") and (
        mode=="enchant" and "Enchantment" in spec["lines"][1] or
        mode=="artifact" and "Artifact" in spec["lines"][1] or
        mode=="human" and "Human" in spec["lines"][1] or
        mode=="kithkin" and "Kithkin" in spec["lines"][1])
    helper,price={
        "green":("Llanowar Elves","G"),"black":("Typhoid Rats","B"),
        "merfolk":("Universal Automaton","G"),"outlaw":("Universal Automaton","G"),
        "legendOne":("Eager Cadet","W"),"human":("Eager Cadet","W"),
        "deathHuman":("Eager Cadet","W"),"enchant":("Fervor","GGR")
    }.get(mode,("Memnite",""))
    if own_entry:
        helper,price="Memnite",""
    copies=18 if mode=="battalion" else 4
    spell="Stone Rain" if mode=="deathLand" else "Murder"
    deck=({name:12,spell:4,helper:16,"Mana Confluence":28} if leave else
          {name:12,helper:copies,"Mana Confluence":48-copies})
    with table(deck,1,life=40,opponent={"Memnite":60}) as t:
        t.use("hand","Mana Confluence")
        if leave or own_entry or attack:
            for _ in range(2 if mode=="battalion" else 1):
                pay(t,price)
                t.use("hand",helper)
                main(t,1)
        second(t)
        play_other(t,"Memnite")
        t.forward(lambda:t.seat==2 and not t.view["stackCount"])
        play_other(t,"Memnite")
        count=max(len(colors),3 if leave else 1,len(price))
        turn=3
        main(t,turn)
        for i in range(1,count):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        t.forward(lambda:any(c["name"]==name for c in t.own["battlefield"]))
        source=permanent(t.own,name)
        side=int(aim=="enemy")
        if not own_entry:
            main(t,turn)
            if leave:
                main(t,turn+2)
                pay(t,"GGR" if spell=="Stone Rain" else "GBB")
                t.use("hand",spell)
                side=int(mode=="deathEnemy")
                t.choose(key(permanent(t.opp if side else t.own,
                                       "Mana Confluence" if spell=="Stone Rain" else helper)))
            elif attack:
                t.forward(lambda:t.seat==1 and t.view["turn"]>turn and t.request["kind"]=="InputAttack")
                for c in t.own["battlefield"]:
                    if c["name"] in (name,helper):
                        t.choose(f"attack:{c['id']}:player:2")
                t.choose("ok")
            else:
                main(t,turn+2)
                pay(t,price)
                t.use("hand",helper)
                t.forward(lambda:any(c["name"]==helper for c in t.own["battlefield"]))
        if aim in ("self","pirate","merfolk","opponent","any","seats") or (
                leave and aim=="own" or mode=="enchant" and not own_entry):
            # An enchantment such as Fervor may already have changed the source.
            dest=permanent(t.own,name)
        else:
            dest=permanent(t.opp if side else t.own,"Memnite" if side else helper)
        resolve_event(t,name,spec,source,dest,side)
