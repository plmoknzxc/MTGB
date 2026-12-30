"""Replay every reviewed path through a normal two-seat worker, including target selection."""
from single166_checks import held, play, target, permanent, table, seen, LAND, KEYS

HELPERS={"targeted":("Hornet Sting","G"),"hurt":("Hornet Sting","G"),"second":("Divination","UGG"),"twice":("Holy Day","W"),"l":(LAND,""),"d":("Vindicate","WBG"),"dead":("Vindicate","WBG"),
         "deadart":("Vindicate","WBG"),"spirit":("Lantern Kami","W"),"rally":("Expedition Envoy","W"),
         "body":("Memnite",""),"foreign":("Holy Day","W"),
         "enemydead":("Vindicate","WBG"),"ally":("Memnite",""),"art":("Bone Saw",""),
         "ench":("Glorious Anthem","WWG"),"enchant":("Glorious Anthem","WWG"),
         "instant":("Holy Day","W"),"artspell":("Bone Saw","")}


def check(name,spec,colors):
    if spec["paths"][0].startswith("components:"):
        from quantity_checks import check
        from scenarios171 import COMPONENT_CASES
        plan = COMPONENT_CASES[name][2]["plan"]
        # Generic symbols may follow X (e.g. X 2 R R).
        cost = plan["cost"].split()
        symbols = [v for v in cost if not v.isdigit()]
        symbols += ["G"] * sum(int(v) for v in cost if v.isdigit())
        return check(name,spec,symbols,plan)
    if spec["paths"][0].startswith("qty:"):
        from quantity_checks import check as scaled
        return scaled(name,spec,colors)
    idx=0
    for path in spec["paths"]:
        try:
            if path.startswith("mana:"):
                opts=path.split(":")[2].split(",")[0]
                for symbol in ([opts[:-4]] if opts.endswith(".all") else opts):
                    replay(name,spec,colors,path,idx,symbol)
            else:replay(name,spec,colors,path,idx)
        except Exception as exc:
            raise AssertionError((name,path,idx,str(exc)[:200])) from exc
        idx+=path.startswith("a:")
    assert idx==len(spec["costs"])
    if "Ward:PayLife<3>" in spec["keys"]:ward_life(name,3)


def replay(name,spec,colors,path,index,symbol=None):
    from pipeline_smoke import pay
    if "2W" in spec["lines"][0]:colors=[v[-1] for v in spec["lines"][0].split(":")[1].split()]
    ev,who,expected=path.split(":")
    effects=expected.split(",")
    if ev in ("storm", "rebound", "opt", "prevent", "hand", "lands", "leaveyard", "sacrifice", "drain", "sweep"):
        from transitions179_checks import replay_transition
        if ev in ("rebound", "opt"):
            replay_transition(name, spec, colors, ev, who, expected, decline=True)
        return replay_transition(name, spec, colors, ev, who, expected)
    if ev in ("flash","combatspell"):
        from variants178_checks import timing
        return timing(name,colors,ev,who)
    if ev in ("mode0","mode1","buy","retrace","jump"):
        from variants178_checks import variant
        return variant(name,spec,colors,ev,who,effects)
    land="Land" in spec["lines"][1].split(":")[1].split()
    if land:colors=[]
    helper,cost=HELPERS.get("d" if ev=="lost" else ev,(None,""))
    if ev=="d" and any("Protection" in k for k in spec["keys"]):helper,cost="Murder","BBG"
    aura="Aura" in spec["lines"][1].split(":")[1].split()
    active=ev=="a"
    if ev=="host" or "umbra" in effects:helper,cost="Vindicate","WBG"
    if ev=="discount":helper,cost="Divination","UG"
    if "untilgone" in effects:helper2="Vindicate"
    if ev=="sp" and who=="l":helper,cost="Forest",""
    if ev=="gain":helper,cost="Chaplain's Blessing","W"
    if ev=="green":helper,cost="Giant Growth","G"
    if active:
        cost=[x for sym in spec["costs"][index].split() for x in (
            ["G"]*int(sym) if sym.isdigit() else [sym] if sym in "WUBRG" else [])]
    prep="Memnite" if aura or who=="f" or ev in ("dead","attack") else "Bone Saw" if who=="r" else None
    if ev=="deadart":prep="Bone Saw"
    if aura and ev in ("host","threshold","delirium") or "umbra" in effects:prep="Leatherback Baloth"
    if "sacbody" in spec["paths"][0]:prep="Memnite"
    if "sacbody" in effects or ev=="attack" or ev=="own" and who=="f":prep="Memnite"
    if "large" in effects:prep="Leatherback Baloth"
    if "tappedonly" in effects:prep="Llanowar Elves"
    if "untap" in effects and who in ("f","r"):prep="Llanowar Elves" if who=="f" else "Mox Pearl"
    extra={s for s in (prep,helper) if s and s!=LAND}
    if ev=="twice":extra.add("Bone Saw")
    if "untilgone" in effects:extra.add(helper2)
    deploy="Memnite" if "putbody" in effects else "Forest" if set(effects)&{"putland","puttapped"} else None
    if deploy:extra.add(deploy)
    pool={name:10,LAND:50-10*len(extra),**dict.fromkeys(sorted(extra),10)}
    observed=[]
    enemy="Phyrexian Walker" if "reattach" in effects else "Ornithopter" if ev=="wing" else "Memnite"
    with table(pool,1,life=150,opponent={"Forest":30,"Llanowar Elves":30} if name=="Nekrataal" else {enemy:60}) as t:
        def quiet():
            return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]
        def at(turn):
            return quiet() and t.view["phase"]=="MAIN1" and t.seat==(1 if turn%2 else 2) and t.view["turn"]==turn
        def go(stop,preferred=None):
            for _ in range(220):
                if stop():return
                opts=t.options
                kind=t.request["kind"]
                if kind in ("Scry","Surveil") and any(k.startswith("scry-top:") for k in opts):
                    from arrange_smoke import private
                    private(t)
                    assert t.seat==1 and any(k.startswith("scry-bottom:") for k in opts)
                    observed.append(kind)
                    k=next(k for k in opts if k.startswith("scry-top:"))
                elif "返场的心底嘶喊" in t.request.get("message","") and "ok" not in opts:
                    assert t.seat==1
                    k=foe
                elif kind=="InputSelectTargets" and preferred and preferred in opts:
                    k=preferred
                    preferred=None
                elif deploy and "从手牌中选择一张" in t.request.get("message","") and not any(o.get("selected") for o in t.request["options"]) and opts.get("ok")!="确认选择":
                    k=next(k for k in opts if k.startswith("card:"))
                elif "yes" in opts:k="yes"
                elif "ok" in opts:k="ok"
                elif "choice:0" in opts:k="choice:0"
                else:k=next(o["id"] for o in t.request["options"] if not o.get("selected") and o["id"]!="cancel")
                t.choose(k)
            raise AssertionError((name,t.view["turn"],t.view["phase"],t.request["kind"]))
        def stack(kind):
            return any(c["kind"]==kind and c["source"]["name"]==name for c in t.view["stackItems"])
        for turn in range(1,50):
            go(lambda:at(turn))
            if turn%2==0:
                if turn==2:
                    if name=="Nekrataal":
                        play(t,2,"Forest")
                        play(t,2,"Llanowar Elves")
                    else:play(t,2,enemy)
                    go(quiet)
                continue
            if held(t,1,LAND) and not (land and turn>=3 and held(t,1,name) and all(held(t,1,k) for k in extra)):play(t,1,LAND)
            needed=len(colors)+len(cost) if ev=="foreign" else max(len(colors),len(cost))
            if "untilgone" in effects or prep=="Leatherback Baloth":needed=max(3,needed)
            if turn<3 or sum(c["name"]==LAND for c in t.own["battlefield"])<max(3 if "large" in effects else 1,needed):continue
            if not all(held(t,1,k) for k in [name,*extra]):continue
            if ev=="l" and not held(t,1,LAND):continue
            break
        else:raise AssertionError("fixture")
        if prep:
            if prep=="Leatherback Baloth":pay(t,"GGG")
            if prep=="Llanowar Elves":pay(t,"G")
            play(t,1,prep)
            go(quiet)
            if prep in ("Llanowar Elves","Leatherback Baloth"):
                turn+=2
                go(lambda:at(turn))
            if "tappedonly" in effects:t.use("battlefield",prep)
        foe=target(permanent(t.opp,"Llanowar Elves" if name=="Nekrataal" else enemy))
        friend=target(permanent(t.own,prep)) if prep else None
        goal={"b":"player:2","m":foe,"x":foe,"f":friend,"r":friend}.get(who)
        if ev=="e" and "untap" in effects:
            go(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
            t.choose("attack-all");t.choose("ok")
            turn+=2
            go(lambda:at(turn))
            assert permanent(t.opp,enemy)["tapped"]
        if "large" in effects or "tappedonly" in effects:goal=friend
        if who=="l":
            if ev=="sp":
                turn+=2
                go(lambda:at(turn))
                play(t,1,"Forest")
                go(quiet)
                goal=target(permanent(t.own,"Forest"))
            else:goal=target(permanent(t.own,LAND))
        pay(t,colors)
        play(t,1,name)
        if not land:
            go(lambda:stack("spell"),foe if "control" in effects else friend if aura else goal)
            seen(t,name,"spell")
        kind="spell" if ev=="sp" else "ability" if active else "trigger"
        if symbol:
            go(quiet,goal or "player:2")
            src=permanent(t.own,name)
            assert src["tapped"]==spec["entersTapped"]
            go(lambda:at(turn+2))
            life=t.own["life"]
            t.use("battlefield",name)
            if t.request["kind"]=="dialog":
                if effects[-1] in ("base","charge"):
                    t.choose(next(k for k,v in t.options.items() if ("充电" in v)==("charge" in effects) and "{"+symbol+"}" in v))
                    if t.request.get("message")=="ManaColor":t.color(symbol)
                    after=permanent(t.own,name)
                    assert next(c["count"] for c in after["counters"] if c["kind"]=="CHARGE")==2-int("charge" in effects)
                elif t.request["message"]=="ManaColor":t.color(symbol)
                else:
                    if "skip" in effects or "normal" in effects:
                        t.choose(next(k for k,v in t.options.items() if "{"+symbol+"}" in v))
                        if t.request.get("message")=="ManaColor":t.color(symbol)
                    else:t.choose(next(k for k,v in t.options.items() if "{"+symbol+"}" in v and k!="choice:0" or k=="choice:0" and len(spec["costs"])==0))
            assert t.own["manaPool"]==[symbol.count(c) for c in "WUBRGC"],t.own["manaPool"]
            assert permanent(t.own,name)["tapped"] and t.own["life"]==life-int("lose1" in effects)
            if "skip" in effects or "normal" in effects:
                go(lambda:at(turn+4))
                assert permanent(t.own,name)["tapped"]==("skip" in effects)
                go(lambda:at(turn+6))
                assert not permanent(t.own,name)["tapped"]
            return
        if ev=="static" and "umbra" in effects:
            go(lambda:at(turn+2))
            pay(t,cost)
            play(t,1,helper)
            t.choose(friend)
            go(quiet)
            assert any(target(c)==friend for c in t.own["battlefield"])
            assert not any(c["name"]==name for c in t.own["battlefield"])
            return
        if ev in ("static","threshold","delirium","own","swing","discount"):
            go(quiet)
            assert permanent(t.own,name)["printingKey"]==KEYS[name]
            if "control" in effects:assert any(target(c)==foe for c in t.own["battlefield"])
            if ev=="discount":
                go(lambda:at(turn+2))
                pay(t,cost)
                play(t,1,helper)
                go(lambda:any(x["source"]["name"]==helper for x in t.view["stackItems"]))
                seen(t,helper,"spell")
                assert t.own["manaPool"]==[0]*6
            if ev=="own":
                go(lambda:at(turn+1))
                assert permanent(t.own,name)["printingKey"]==KEYS[name]
            if ev=="swing":
                go(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
                c=permanent(t.own,name)
                t.choose("attack:"+str(c["id"])+":player:2")
                t.choose("ok")
                go(lambda:quiet() and t.view["phase"]=="MAIN2")
            return
        if ev not in ("e","sp","land","aura"):
            go(quiet,goal)
            src=permanent(t.own,name)
            assert src["printingKey"]==KEYS[name]
            if ev=="end" and "untap" in effects:t.use("battlefield",prep)
            if ev not in ("upkeep","oppup","end","drawn","otherdraw","combat"):
                if not (ev=="hit" and "end:s:selfsac" in spec["paths"]):
                    turn+=1 if ev in ("opponent","enemy","foreign","wing","block") else 2
                if active and "destroy" in effects and index==1:
                    go(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
                    t.choose("attack-all");t.choose("ok")
                go(lambda:at(turn))
                if ev=="foreign":go(lambda:quiet() and t.seat==1 and t.view["turn"]==turn)
                if ev=="instant" and "untap" in effects:
                    if spec["costs"]:
                        t.use("battlefield",name)
                        t.choose("choice:0")
                        go(quiet,"player:2")
                    else:
                        go(lambda:t.request["kind"]=="InputAttack")
                        t.choose("attack:"+str(src["id"])+":player:2")
                        t.choose("ok")
                        go(lambda:quiet() and t.view["phase"]=="MAIN2")
                    assert permanent(t.own,name)["tapped"]
                if "sleep" in effects or (ev=="spirit" and "untap" in effects) or (active and "hit:s:energy2" in spec["paths"]):
                    if not permanent(t.own,name)["tapped"]:
                        go(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
                        t.choose("attack:"+str(src["id"])+":player:2")
                        t.choose("ok")
                        go(lambda:quiet() and t.view["phase"]=="MAIN2")
                    assert permanent(t.own,name)["tapped"]
                    if "sleep" in effects:
                        turn+=2
                        go(lambda:at(turn))
                        assert permanent(t.own,name)["tapped"]
                elif not active and prep and "untap" in effects:t.use("battlefield",prep)
                if active:
                    if "destroy" in effects and index==1:
                        assert permanent(t.opp,"Memnite")["tapped"]
                    if "untap" in effects and prep:t.use("battlefield",prep)
                    pay(t,cost)
                    t.choose(target(src))
                    assert t.options["choice:"+str(index)]==spec["triggerTexts"][str(index)]
                    t.choose("choice:"+str(index))
                elif ev in ("wing","block"):
                    go(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
                    t.choose("attack-all");t.choose("ok")
                    go(lambda:t.request["kind"]=="InputBlock" and t.seat==1)
                    t.choose(f"block:{src['id']}:{permanent(t.opp,enemy)['id']}")
                    t.choose("ok")
                elif ev in ("attack","hit","blocked"):
                    go(lambda:t.request["kind"]=="InputAttack")
                    c=src if src["creature"] else permanent(t.own,prep)
                    t.choose("attack:"+str(c["id"])+":player:2")
                    if effects[0].startswith("other") or effects[0]=="allFirstStrike":
                        t.choose("attack:"+str(permanent(t.own,"Memnite")["id"])+":player:2")
                    t.choose("ok")
                    if ev=="blocked":
                        go(lambda:t.request["kind"]=="InputBlock")
                        t.choose(f"block:{permanent(t.opp,'Memnite')['id']}:{c['id']}")
                        t.choose("ok")
                elif ev in ("enemy","opponent"):play(t,2,"Memnite")
                else:
                    if ev=="twice":
                        play(t,1,"Bone Saw")
                        go(quiet)
                    pay(t,cost)
                    play(t,1,helper)
                    if ev in ("targeted","hurt","green"):t.choose(friend if who=="f" else target(src))
                    if ev=="deadart":t.choose(friend)
                    if ev=="host":t.choose(friend)
                    if ev in ("lost","d","dead","enemydead"):
                        t.choose({"lost":target(src),"d":target(src),"dead":friend,"enemydead":foe}[ev])
        if ev in ("host","dead","deadart","lost","d","enemydead","hurt"):
            go(lambda:not any(item["kind"]=="spell" and item["source"]["name"]==helper for item in t.view["stackItems"]),goal)
        go(lambda:stack(kind),target(src) if ev in ("attack","targeted","foreign") and who=="s" else goal)
        seen(t,name,kind)
        if active:
            assert next(i["description"] for i in t.view["stackItems"] if i["kind"]=="ability" and i["source"]["name"]==name)==spec["triggerTexts"][str(index)]
        observed.clear()
        before=t.own,t.opp
        go(lambda:not stack(kind) and t.request["kind"]=="InputPassPriority")
        for s,(old,new) in enumerate(zip(before,(t.own,t.opp))):
            def delta(op):
                prefix=op+("B" if s else "")
                return sum(int(x[len(prefix):]) for x in effects if x.startswith(prefix) and x[len(prefix):].isdigit())
            # The fixture targets our own Forest. Only controller damage follows
            # its controller. A plain destroy-and-scry spell costs no extra life.
            loss = delta("lose")
            if ev == "sp" and who == "l" and "loseB2" in effects:
                loss = 0 if s else 2
            assert new["life"]-old["life"]==delta("life")-loss,"life"
            draws=delta("draw")+delta("afterdraw")
            assert old["libraryCount"]-new["libraryCount"]==draws+delta("mill")-int(not s and bool({"deadshuffle","deadtop","totop","shuffle"}&set(effects)))-int(s and "foetop" in effects),"library"
            if (draws or who not in ("x","f","r")) and not {"bounce","return"}&set(effects):
                base=0 if ("emptyB" if s else "empty") in effects else old["handCount"]
                assert new["handCount"]-base==draws-delta("drop")-int(not s and deploy is not None)+int(not s and "backhand" in effects),"hand"
        if "untilgone" in effects:
            assert not any(target(c)==foe for c in t.opp["battlefield"])
            go(lambda:at(turn+2))
            pay(t,"WBG")
            play(t,1,helper2)
            t.choose(target(permanent(t.own,name)))
            go(quiet)
            assert target(permanent(t.opp,enemy))!=foe
        if "backhand" in effects:assert held(t,1,prep)
        if "reattach" in effects:assert permanent(t.own,name)["id"]!=src["id"]
        if "backplus" in effects or "backmine" in effects:assert target(permanent(t.own,prep))!=friend
        if effects[0].startswith("spend"):
            assert not any(c["kind"]=="ENERGY" and c["count"] for c in t.own["counters"])
        if deploy:
            added=[c for c in t.own['battlefield'] if c['id'] not in {v['id'] for v in before[0]['battlefield']}]
            assert len(added)==1 and added[0]['tapped']==("puttapped" in effects)
            assert added[0]['name'] in ([deploy,LAND] if "putland" in effects else [deploy])
        if "tap" in effects and "dmg1" not in effects:
            assert permanent(t.opp if who=="x" else t.own,"Memnite" if who=="x" else name)["tapped"]
        if "sleep" in effects or (ev=="spirit" and "untap" in effects):
            assert not permanent(t.own,name)["tapped"]
        if "sacfoe" in effects:assert len(t.opp["battlefield"])==len(before[1]["battlefield"])-1
        if "selfsac" in effects:assert not any(c["name"]==name for c in t.own["battlefield"])
        if "tappedonly" in effects:assert held(t,1,prep)
        elif "bounce" in effects:assert held(t,2 if who=="x" else 1,"Memnite" if who=="x" else name)
        if "return" in effects:assert t.own["handCount"]==before[0]["handCount"]+1 and held(t,1,name)
        if "taphost" in effects:assert permanent(t.own,"Memnite")["tapped"]
        if "blink" in effects:assert permanent(t.own,name)["id"]!=src["id"]
        if ev=="sp" and who=="l":assert not any(target(c)==goal for c in t.own["battlefield"])
        elif "large" in effects or who=="l":assert not any(target(c)==goal for c in t.own["battlefield"])
        elif "destroy" in effects and who=="r":assert not any(target(c)==friend for c in t.own["battlefield"])
        elif "destroy" in effects or "exile" in effects or "foetop" in effects:assert not any(target(c)==foe for c in t.opp["battlefield"])
        if "steal" in effects:assert any(target(c)==foe and not c["tapped"] for c in t.own["battlefield"])
        if "stun3" in effects:assert any(c["kind"]=="STUN" and c["count"]==3 for c in permanent(t.opp,"Memnite")["counters"])
        for effect in effects:
            if not effect.startswith("tk"):continue
            amount,key,*flags=effect[2:].split(".")
            for seat,(old,new) in enumerate(zip(before,(t.own,t.opp))):
                prior={c["id"] for c in old["battlefield"]}
                tokens=[c for c in new["battlefield"] if c.get("token") and c["id"] not in prior]
                assert len(tokens)==(int(amount) if "both" in flags or seat==int("opp" in flags) else 0),"tokens"
                for card in tokens:
                    assert card["tapped"]==("tap" in flags)
                    assert card["name"]==spec["tokenName"],(card["name"],spec["tokenName"])

        for effect in effects:
            if effect.startswith("pool"):
                assert t.own["manaPool"]==[v+effect[4:].count(c) for v,c in zip(before[0]["manaPool"],"WUBRGC")]
            if effect.startswith("energy"):
                assert any(c["kind"]=="ENERGY" and c["count"]==int(effect[6:]) for c in t.own["counters"])
            if effect in ("scry1","scry2","surveil1","surveil2"):
                assert observed==[effect[:-1].capitalize()]*int(effect[-1]),observed
            if effect=="untap" and ev=="blocked":assert not permanent(t.own,name)["tapped"]
            if effect=="untap" and ev in ("instant","end","attack"):
                assert not permanent(t.own,prep if ev!="instant" else name)["tapped"]
            if effect=="stun1":
                assert any(c["kind"]=="STUN" and c["count"]==1 for c in permanent(t.opp,"Memnite").get("counters",[]))


def ward_life(name,price):
    from static_smoke import main
    from evasion_smoke import play_other
    for accept,life in [(True,20),(False,20),(False,price-1)]:
        with table({name:12,"Swamp":48},1,life=life,opponent={"Island":36,"Unsummon":24}) as t:
            for turn in (1,3,5):
                main(t,turn)
                t.use("hand","Swamp")
            t.use("hand",name)
            main(t,5)
            obj=target(permanent(t.own,name))
            def other_main():
                t.forward(lambda:t.view["turn"]==6 and t.seat==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
            other_main()
            play_other(t,"Island")
            other_main()
            play_other(t,"Unsummon")
            t.choose(obj)
            stack=t.view["stackItems"]
            assert len(stack)==2 and "守护" in stack[0]["description"] and str(price)+"点生命" in stack[0]["description"],stack[0]["description"]
            t.forward(lambda:"yes" in t.options or t.view["stackCount"]==0)
            if life>=price:
                assert t.seat==2 and str(price)+"点生命" in t.request["message"]
                t.choose("yes" if accept else "no")
            else:
                assert "yes" not in t.options
            other_main()
            assert any(target(z)==obj for z in t.own["battlefield"])!=accept
            assert t.opp["life"]==life-(price if accept else 0)
