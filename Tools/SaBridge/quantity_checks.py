"""Exercise scaled card profiles through normal two-view play in addition to native fixtures."""
from single166_checks import LAND, held, play, advance, target, seen, permanent, table


def check(name, spec, colors, plan=None):
    from pipeline_smoke import pay
    program = (plan or {}).get("program", [])
    assert len(program) <= 2
    activation = program[1] if len(program) == 2 else None
    price_symbols = []
    if activation:
        assert activation["activation"]
        for v in activation["cost"].split():
            price_symbols.extend(["G"] * int(v) if v.isdigit() else [v])
    if program:
        plan = program[0]
    if plan is not None:
        metric = plan["metric"] + ".base"
        path = ("enter" if plan["body"] else "cast") + ".chain." + plan["target"]
    else:
        _, metric, path = spec["paths"][0].split(":")
    phase, op, *parts = path.split(".")
    scope = parts[0] if parts else ""
    paid = metric.startswith("paid.")
    if paid:
        assert colors[0] == "X"
        colors = colors[1:] + ["G","G"]
    from component_lab import FILTERS
    payment = (plan or {}).get("payment","")
    discard = payment.startswith("Discard")
    enemy = "Forest" if scope in FILTERS and "Land" in FILTERS[scope] else "Memnite"
    with table({name:12, "Memnite":12, LAND:36}, 1, life=150, opponent={enemy:60}) as t:
        def ready():
            return not t.view["stackCount"] and t.request["kind"]=="InputPassPriority"

        def stack(kind):
            return any(x["source"]["name"] == name and x["kind"] == kind for x in t.view["stackItems"])

        for turn in range(1, 55):
            advance(t,name,lambda: ready() and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                    and t.seat == (1 if turn%2 else 2))
            if turn == 2:
                play(t,2,enemy)
            if turn % 2 == 0:
                continue
            if held(t,1,LAND):
                play(t,1,LAND)
            if not t.own["battlefield"] or not any(c["name"]=="Memnite" for c in t.own["battlefield"]):
                if held(t,1,"Memnite"):
                    play(t,1,"Memnite")
                    advance(t,name,ready)
            if (turn >= 3 and held(t,1,name) and any(c["name"]=="Memnite" for c in t.own["battlefield"])
                    and (not discard or held(t,1,LAND))
                    and sum(c["name"] == LAND for c in t.own["battlefield"]) >= len(colors) + len(price_symbols)):
                break
        else:
            raise AssertionError("missing mana or fixture")
        friend = target(permanent(t.own,"Memnite"))
        foe = target(permanent(t.opp,enemy))
        goal = {"player":"player:2","enemy":"player:2","any":"player:2",
                "foe":foe,"body":friend,"ally":friend}.get(scope) if op!="team" else None
        if scope in FILTERS:
            goal=foe
        pay(t,colors)
        before=t.own,t.opp
        price=target(held(t,1,LAND)) if discard else friend
        play(t,1,name)
        if payment:
            assert t.request["kind"]=="InputSelectCardsFromList",(name,t.request["kind"],t.options)
            old=t.request["requestId"]
            t.choose("cancel")
            assert held(t,1,name) and not t.view["stackCount"]
            play(t,1,name)
            t.choose(price,reject=True,stale=old)
            t.choose(price)
            t.choose("ok")
        if paid:
            from variable_smoke import numeric
            assert "X" in t.request["message"]
            numeric(t,2,True)
            old=t.request["requestId"]
            t.choose("cancel")
            assert held(t,1,name) and not t.view["stackCount"]
            play(t,1,name)
            t.choose("choice:2",reject=True,stale=old)
            t.choose("choice:2")
        advance(t,name,lambda:stack("spell"),goal)
        seen(t,name,"spell")
        if payment:
            item=LAND if discard else "Memnite"
            assert t.own["graveyard"].count(item)==before[0]["graveyard"].count(item)+1
        if paid:
            for view in t.frame["views"]:
                item=view["stackItems"][0]
                assert item["hasXValue"] and item["xValue"]==2
        if phase=="enter" and not (plan or {}).get("plain"):
            advance(t,name,lambda:stack("trigger"),goal)
            seen(t,name,"trigger")
        if goal:
            for view in t.frame["views"]:
                top = view["stackItems"][0]
                assert top["source"]["name"] == name
                arrow, = top["targets"]
                assert arrow["kind"]+":"+str(arrow["id"]) == goal, (name,goal,arrow)
        advance(t,name,ready)
        if plan and (activation or scope in FILTERS or payment or any(x["op"]=="Token" for x in plan["ops"])):
            life=[p["life"] for p in before]
            cards=[p["handCount"] for p in before]
            cards[0]-=1+int(discard)
            for effect in plan["ops"]:
                kind=effect["op"]
                seat=int(effect["scope"] in ("them","controller"))
                n=int(effect.get("n",0))
                if kind in ("Destroy","ChangeZone"):
                    assert not any(target(c)==goal for c in t.opp["battlefield"])
                    cards[1]+=int(effect.get("dest")=="Hand")
                elif kind=="Token":
                    for i,p in enumerate((t.own,t.opp)):
                        made=[c for c in p["battlefield"] if c.get("token")]
                        assert len(made)==(n if i==seat else 0)
                        assert all(c["name"]==spec["tokenName"] and c["tapped"]==effect["tapped"] for c in made)
                elif kind=="Draw":
                    cards[seat]+=n
                elif kind in ("GainLife","DealDamage","LoseLife"):
                    life[seat]+=n if kind=="GainLife" else -n
                else:
                    raise AssertionError(kind)
            for i,p in enumerate((t.own,t.opp)):
                assert (p["life"],p["handCount"])==(life[i],cards[i]),(name,i,life,cards,p["life"],p["handCount"])
        if activation:
            assert t.seat == 1
            pay(t, price_symbols)
            aim = {"enemy":"player:2", "body":friend, "":None}[activation["target"]]
            life = [p["life"] for p in (t.own,t.opp)]
            hands = [p["handCount"] for p in (t.own,t.opp)]
            stats = {}
            for effect in activation["ops"]:
                seat = {"enemy":1,"them":1,"me":0,"source":0,"body":0}[effect["scope"]]
                if effect["op"] == "Draw":
                    hands[seat] += int(effect["n"])
                elif effect["op"] in ("LoseLife","DealDamage","GainLife"):
                    life[seat] += int(effect["n"]) * (1 if effect["op"]=="GainLife" else -1)
                elif effect["op"] == "Pump":
                    obj = {"source":name,"body":"Memnite"}[effect["scope"]]
                    for field,delta in (("power","p"),("toughness","t")):
                        val = effect[delta]
                        if "X" in val:
                            # The fixture starts with one artifact. Include new artifact tokens.
                            assert activation["metric"]=="artifacts"
                            count = 1 + sum(int(x["n"]) for x in plan["ops"]
                                            if x["op"]=="Token" and x["scope"]=="me" and "_a_" in x["token"])
                            val = val.replace("X",str(count))
                        stats.setdefault((obj,field),int(permanent(t.own,obj)[field]))
                        stats[obj,field] += int(val)
                else:
                    raise AssertionError(effect)
            t.use("battlefield",name)
            advance(t,name,lambda:stack("ability"),aim)
            seen(t,name,"ability")
            for view in t.frame["views"]:
                top = view["stackItems"][0]
                assert top["source"]["name"] == name
                assert top["description"] == spec["triggerTexts"]["0"], (name, top["description"], spec["triggerTexts"])
                assert [a["kind"]+":"+str(a["id"]) for a in top["targets"]] == ([aim] if aim else [])
            advance(t,name,ready)
            assert permanent(t.own,name)["tapped"] == activation["tap"]
            for i,p in enumerate((t.own,t.opp)):
                assert (p["life"],p["handCount"]) == (life[i],hands[i])
            for (obj,field),value in stats.items():
                assert int(permanent(t.own,obj)[field]) == value
        if phase=="cast":
            assert name in t.own["graveyard"]
        elif phase=="static" and op!="discount" and metric.startswith(("own.Land.","own.Creature.","own.Artifact.","all.Creature.")):
            card=permanent(t.own,name)
            if op=="set":
                creature="Creature" in spec["lines"][1].split(":")[1].split()
                artifact="Artifact" in spec["lines"][1].split(":")[1].split()
                value={"own.Land":len(t.own["battlefield"])-2, "own.Creature":1+int(creature),
                       "own.Artifact":1+int(artifact),"all.Creature":2+int(creature)}[metric.rsplit(".",1)[0]]
                for field,modifier in zip(("power","toughness"),parts):
                    if modifier!="0":
                        assert int(card[field])==value,(field,card.get(field),value)
        elif phase=="enter" or op=="discount":
            permanent(t.own,name)
        else:
            assert name in t.own["graveyard"] or any(c["name"]==name for c in t.own["battlefield"])
