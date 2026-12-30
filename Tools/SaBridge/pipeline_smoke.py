"""Replay every admitted profile through actual two-seat input and public views."""
import json
import os
import re
from validate_runtime import prioritize_profiles, run_profiles
from time import monotonic
from pathlib import Path
from auto_family import APPROVED, NUMBERED
from land_smoke import KEYS, table
from static_smoke import main, permanent
from evasion_smoke import play_other
from equipment_smoke import key


def pay(t,colors):
    for color in colors:
        t.use("battlefield","Mana Confluence")
        t.choose(next(k for k,v in t.options.items() if v.endswith("{"+color+"}。")))


def resolve_module(t,name,spec):
    def on_stack():
        return any(x["description"]==spec["trigger"] and x["source"]["name"]==name
                   for x in t.view["stackItems"])
    t.forward(on_stack)
    count=2 if spec["event"] in ("dies_other","dies_any") else 1
    for view in t.frame["views"]:
        items=[x for x in view["stackItems"] if x["source"]["name"]==name]
        assert len(items)==count
        for item in items:
            assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name]
            assert item["kind"]==("spell" if spec["event"]=="spell" else "trigger")
    before=t.view["players"]
    t.forward(lambda: not on_stack())
    for view in t.frame["views"]:
        for i,c in enumerate(view["players"]):
            life=draw=mill=0
            for op,x,y in spec["ops"]:
                n=(x,y)[i]*count
                if op=="GainLife": life+=n
                if op in ("LoseLife","DealDamage"): life-=n
                if op=="Draw": draw+=n
                if op=="Mill": mill+=n
                if i==0 and op in ("Pump","PutCounter"):
                    source=permanent(c,name)
                    old=permanent(before[i],name)
                    assert source["power"]==old["power"]+x*count and source["toughness"]==old["toughness"]+y*count
            assert c["life"]-before[i]["life"]==life
            assert c["handCount"]-before[i]["handCount"]==draw
            assert before[i]["libraryCount"]-c["libraryCount"]==draw+mill


def finish_targets(t,spec):
    if spec.get("optional"):
        t.forward(lambda:t.request["kind"]=="InputConfirm" or not t.view["stackCount"])
        assert t.request["kind"]=="InputConfirm" and t.seat==1 and set(t.options)=={"yes","no"}
        assert "是否" in t.request["message"]
        t.choose("yes")
    t.forward(lambda:not t.view["stackCount"] and t.request["kind"]!="InputSelectCardsFromList")


def recovery_match(name,spec,colors):
    from target_entry_smoke import check_choice
    selector=spec["target"]
    sample={"Enchantment.YouOwn":"Holy Strength","Sorcery.YouOwn":"Divination",
            "Instant.YouOwn,Sorcery.YouOwn":"Shock","Instant.YouOwn":"Shock",
            "Land.YouOwn":"Island"}.get(selector,"Memnite")
    event=spec["event"]
    entry=event=="target_enter"
    activation=event=="target_activate"
    with table({name:12,sample:19,"Mana Confluence":29},1,life=40) as t:
        # Build the graveyard through real cleanup choices. Both copies must
        # have distinct ids even if the player has identical printing preferences.
        for turn in (3,5):
            main(t,turn)
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
            t.choose(key(next(c for c in t.own["hand"] if c["name"]==sample)))
            t.choose("ok")
        for i in range(len(colors)):
            turn=7+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        expected=spec["trigger"]
        if activation:
            main(t,turn)
            symbols=re.findall(r"\{([WUBRG1-9])\}",spec["cost"])
            mana="".join("G"*int(s) if s.isdigit() else s for s in symbols)
            for i in range(max(1,len(mana)-len(colors))):
                turn+=2
                main(t,turn)
                if i+len(colors)<len(mana):
                    t.use("hand","Mana Confluence")
            pay(t,mana)
            t.use("battlefield",name)
            expected=spec["cost"]+"："+expected
        if entry:
            t.forward(lambda:t.request["kind"]=="InputSelectTargets")
            check_choice(t,expected)
        else:
            assert t.request["kind"]=="InputSelectTargets" and t.request["abilityKind"]==("ability" if activation else "spell")
            assert t.request["abilityText"]==t.request["message"]==expected
            prior=t.own
            t.choose("cancel")
            assert t.own==prior and not t.view["stackCount"]
            t.use("battlefield" if activation else "hand",name)
        first,second=t.own["graveyardCards"]
        assert first["name"]==second["name"]==sample and first["id"]!=second["id"]
        assert {o["id"]:o["card"]["id"] for o in t.request["options"] if o["id"]!="cancel"}=={
            key(c):c["id"] for c in (first,second)}
        t.choose(key(permanent(t.own,"Mana Confluence")),reject=True)
        t.choose(key(second))
        before=t.own
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["kind"]==("trigger" if entry else "ability" if activation else "spell")
            assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
            dest,=item["targets"]
            assert dest["zone"]=="Graveyard" and dest["id"]==second["id"] and dest["ownerSeat"]==1
            assert dest["card"]["printingKey"]==KEYS[sample]
            if spec.get("sacrifice"):
                assert any(c["name"]==name for c in view["players"][0]["graveyardCards"])
        finish_targets(t,spec)
        for view in t.frame["views"]:
            player=view["players"][0]
            assert player["handCount"]==before["handCount"]+1
            assert [c["id"] for c in player["graveyardCards"] if c["name"]==sample]==[first["id"]]
        added,=[c for c in t.own["hand"] if c["id"] not in {a["id"] for a in before["hand"]}]
        assert added["printingKey"]==KEYS[sample]


def displayed_grants(effects):
    # The wire exposes one landwalk badge and omits internal combat flags.
    hidden={"CantBlock","CantAttackKw","CantAttackOrBlock","MustBeBlocked","Lure",
            "SkipNextUntap","ScalePower","ScaleBoth"}
    return {"LANDWALK" if k.startswith("Walk:") else k.upper().replace(" ","_")
            for k in effects if k not in hidden}


def check_extended(t,name,spec,player):
    event=spec["event"]
    before=t.view["players"]
    for view in t.frame["views"]:
        item,=view["stackItems"]
        assert item["kind"]=={"target_enter":"trigger","target_death":"trigger","target_spell":"spell","target_activate":"ability"}[event]
        assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name]
        if player:
            dest,=item["targets"]
            assert dest["kind"]=="player" and dest["playerSeat"]==dest["id"]==2
        else:
            assert not item["targets"]
    op,n,_=spec["ops"][0]
    if op=="TargetDiscard" and not spec.get("optional"):
        t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
        assert t.seat==2 and t.request["minCount"]==t.request["maxCount"]==n
    finish_targets(t,spec)
    for view in t.frame["views"]:
        mine,theirs=view["players"]
        if player:
            draw=n if op=="TargetDraw" else 0
            discard=n if op=="TargetDiscard" else 0
            mill=n if op=="TargetMill" else 0
            life=n if op=="TargetGainLife" else -n if op in ("DealDamage","TargetLoseLife") else 0
            if op=="HandDamage":
                life=-before[1]["handCount"]
                assert life<0
            assert theirs["life"]==before[1]["life"]+life
            assert theirs["handCount"]==before[1]["handCount"]+draw-discard
            assert theirs["libraryCount"]==before[1]["libraryCount"]-draw-mill
            assert len(theirs["graveyardCards"])==len(before[1]["graveyardCards"])+discard+mill
            assert mine["handCount"]==before[0]["handCount"]+sum(x for o,x,_ in spec["ops"] if o=="Draw")
            assert mine["life"]==before[0]["life"]+sum(x for o,x,_ in spec["ops"][1:] if o=="GainLife")
            continue
        group=spec["target"]
        if group.startswith("Seats:"):
            for side,seat in enumerate(view["players"]):
                affected=group=="Seats:Player" or (group=="Seats:You")==(side==0)
                amount=n if affected else 0
                life=amount if op=="GainLife" else -amount if op in ("DealDamage","LoseLife") else 0
                if side==0 and op=="DealDamage" and "Lifelink" in spec["keys"]:
                    life+=n*(2 if group=="Seats:Player" else 1)
                draw=amount if op=="Draw" else 0
                mill=amount if op=="Mill" else 0
                assert seat["life"]==before[side]["life"]+life
                assert seat["handCount"]==before[side]["handCount"]+draw
                assert seat["libraryCount"]==before[side]["libraryCount"]-draw-mill
                assert len(seat["graveyardCards"])==len(before[side]["graveyardCards"])+mill+int(side==0 and event=="target_spell")
            continue
        for side,seat in enumerate(view["players"]):
            for old in before[side]["battlefield"]:
                if old["name"] not in (name,"Memnite") or old["name"]==name and not spec["creature"]:
                    continue
                applies={"Self":old["name"]==name,"Group:Creature":True,"Group:Creature.YouCtrl":side==0,
                         "Group:Creature.OppCtrl":side==1,"Group:Creature.Other+YouCtrl":side==0 and old["name"]!=name}[group]
                power,tough,keys=old["power"],old["toughness"],set(old["keywords"])
                if applies:
                    for effect,x,y in spec["ops"]:
                        if effect in ("Pump","PutCounter"):
                            power+=x
                            tough+=y
                        else:
                            if effect=="SwapPT":
                                assert power!=tough
                                power,tough=tough,power
                            elif effect in ("Adapt","Monstrosity"):
                                power+=x
                                tough+=x
                            else:
                                keys.update(displayed_grants([effect]))
                if tough<=0:
                    assert not any(c["id"]==old["id"] for c in seat["battlefield"])
                    assert old["name"] in seat["graveyard"]
                    continue
                curr,=[c for c in seat["battlefield"] if c["id"]==old["id"]]
                assert (curr["power"],curr["toughness"],set(curr["keywords"]))==(power,tough,keys)


def check_payment(t,name,spec,old,dest=None):
    payment=spec.get("payment","")
    if spec.get("halfLife"):
        assert t.own["life"]==old["life"]//2
    if spec.get("randomDiscard"):
        spell=spec["event"]=="target_spell"
        count=spec["randomDiscard"]
        assert t.view["stackCount"]==1 and t.request["kind"]!="InputSelectCardsFromList"
        for view in t.frame["views"]:
            owner=view["players"][0]
            assert owner["handCount"]==old["handCount"]-count-int(spell)
            assert len(owner["graveyardCards"])==len(old["graveyardCards"])+count
            available=[c["name"] for c in old["hand"]]
            if spell:
                available.remove(name)
            for discarded in owner["graveyardCards"][-count:]:
                available.remove(discarded["name"])
        return
    if not payment:
        return
    if payment.startswith("PayLife"):
        assert t.own["life"]==old["life"]-int(payment[8])
        return
    assert t.request["kind"]=="InputSelectCardsFromList" and spec["cost"] in t.request["message"]
    assert t.request["minCount"]==t.request["maxCount"]==1 and "ok" not in t.options
    discard=payment.startswith("Discard")
    tap=payment.startswith("tapXType")
    if discard:
        kind=payment.split("/")[1].split(">")[0]
        eligible=[c for c in old["hand"] if kind=="Card" or
                  (kind=="Land" and c["name"]=="Mana Confluence") or
                  (kind=="Creature" and c["name"]!="Mana Confluence") or
                  (kind=="Artifact" and c["name"]=="Memnite")]
        assert set(t.options)=={key(c) for c in eligible}|{"cancel"}
        pick=eligible[-1]
    else:
        assert all(key(c) not in t.options for c in t.opp["battlefield"])
        # Leave the creature enchanted by Holy Strength on the battlefield.
        pick=permanent(old,"Raging Goblin" if payment=="Sac<1/Goblin>" else
                       "Mana Confluence" if payment=="Sac<1/Land>" else
                       name if spec["target"] in ("Enchantment","Creature.withFlying") else "Memnite")
    assert not dest or key(pick)!=dest
    t.choose("card:999999",reject=True)
    t.choose(key(pick))
    assert "ok" in t.options
    t.choose("cancel")
    assert old==t.own and not t.view["stackCount"]
    t.use("battlefield",name)
    if dest:
        t.choose(dest)
    t.choose(key(pick))
    t.choose("ok")
    for view in t.frame["views"]:
        own=view["players"][0]
        assert own["handCount"]==old["handCount"]-int(discard)
        if tap:
            assert permanent(own,pick["name"])["tapped"]
            assert not permanent(own,name)["tapped"] and own["graveyardCards"]==old["graveyardCards"]
            continue
        assert all(c["id"]!=pick["id"] for c in own["battlefield"])
        assert len(own["graveyardCards"])==len(old["graveyardCards"])+1
        assert own["graveyardCards"][-1]["name"]==pick["name"]


def targeted_match(name,spec,colors,lose_aura=False,second_color=False):
    from target_entry_smoke import check_choice
    # Seed 819 puts a free 1/1 artifact creature and the tested card in our opening hand.
    event=spec["event"]
    entry=event=="target_enter"
    activation=event=="target_activate"
    selector=spec["target"]
    group=selector=="Self" or selector.startswith(("Group:","Seats:"))
    if not lose_aura and selector=="Enchantment" and spec.get("payment")=="Sac<1/Creature>":
        targeted_match(name,spec,colors,lose_aura=True)
    player=selector in ("Opponent","Player","Any","Player,Planeswalker","Opponent,Planeswalker")
    own_only="YouCtrl" in selector or selector=="Permanent.YouOwn"
    ops=spec["ops"]
    actions={op for op,_,_ in ops}
    sacrifice=spec.get("sacrifice",False)
    opponent={"Land":"Island","Enchantment":"Holy Strength","Artifact.nonCreature":"Tormod's Crypt"}.get(selector,"Memnite")
    if selector=="Island.OppCtrl,Swamp.OppCtrl":
        opponent="Island"
    deck={"Plains":30,opponent:30} if opponent=="Holy Strength" else {opponent:60}
    helper,price={
        "Creature.Green":("Llanowar Elves","G"),"Creature.Black":("Typhoid Rats","B"),
        "Creature.White":("Eager Cadet","W"),"Creature.Blue":("Fugitive Wizard","U"),
        "Creature.Red":("Raging Goblin","R"),"Creature.withFlying":("Ornithopter",""),
    }.get(selector,("Universal Automaton","G") if "tribe" in spec else
          ("Steel Leaf Champion","GGG") if selector.startswith("Creature.powerGE") else ("Memnite",""))
    if selector=="Creature.nonArtifact+nonBlack":
        helper,price="Eager Cadet","W"
    if selector=="Wall" and event=="target_spell":
        helper,price="Universal Automaton","G"
    asymmetric=not group and (bool(actions & {"SwapPT","ScaleBoth","ScalePower"}) or
                              {"CantBlock","DealDamage"} <= actions)
    if asymmetric:
        helper,price="Maritime Guard","UG"
    if actions & {"PowerCounters","SelfDamage","ManaTough"}:
        helper,price,asymmetric="Maritime Guard","UG",True
    if "ColorBoost" in actions:
        helper,price,asymmetric="Watchwolf","GW",True
    from combat_batch_checks import HELPERS
    if selector in HELPERS:
        helper,price=HELPERS[selector]
    if name=="Goblin Bird-Grabber":
        helper,price="Ornithopter",""
    if spec.get("payment")=="Sac<1/Goblin>":
        helper,price="Raging Goblin","R"
    with table({name:12,helper:4,"Mana Confluence":44},1,life=40,opponent=deck) as t:
        t.use("hand","Mana Confluence")
        reserve=spec.get("payment") in ("Discard<1/Artifact>","Discard<1/Creature>")
        if len(price)<2 and not reserve:
            pay(t,price)
            t.use("hand",helper)
            main(t,1)
        t.forward(lambda:t.seat==2 and t.view["turn"]==2 and t.view["phase"]=="MAIN1")
        if opponent=="Holy Strength":
            play_other(t,"Plains")
        play_other(t,opponent)
        if opponent=="Holy Strength":
            t.choose(key(permanent(t.own,"Memnite")))
        if opponent=="Memnite":
            t.forward(lambda:t.seat==2 and not t.view["stackCount"])
            play_other(t,opponent)
        turn=3
        main(t,turn)
        for i in range(1,max(len(colors),len(price))):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        if len(price)>=2:
            pay(t,price)
            t.use("hand",helper)
            turn+=2
            main(t,turn)
        if activation:
            pay(t,colors)
            t.use("hand",name)
            spell,=t.view["stackItems"]
            assert spell["kind"]=="spell" and spell["source"]["printingKey"]==KEYS[name]
            main(t,turn)
            source=permanent(t.own,name)
            if spec["creature"] and "{T}" in spec["cost"] and "Haste" not in spec["keys"]:
                assert key(source) not in t.options
            from activation_cost_checks import mana as activation_mana
            mana=activation_mana(spec["cost"],second_color)
            if spec.get("ownUpkeep"):
                assert key(source) not in t.options
                turn+=2
                t.forward(lambda:t.seat==1 and t.view["turn"]==turn and t.view["phase"]=="UPKEEP")
            for i in range(0 if spec.get("ownUpkeep") else max(1,len(mana)-len(colors))):
                turn+=2
                main(t,turn)
                if i+len(colors)<len(mana):
                    t.use("hand","Mana Confluence")
        mine=None if reserve else permanent(t.own,helper)
        untap_cost=activation and "{Q}" in spec["cost"]
        if untap_cost:
            assert key(source) not in t.options
            t.forward(lambda:t.request["kind"]=="InputAttack")
            t.choose(f"attack:{source['id']}:player:2")
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2" and not t.view["stackCount"])
            source=permanent(t.own,name)
            assert source["tapped"]
        if ("Untap" in actions or "SkipNextUntap" in actions) and selector!="Land":
            t.forward(lambda:t.request["kind"]=="InputAttack")
            t.choose(f"attack:{mine['id']}:player:2")
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2" and not t.view["stackCount"])
            mine=permanent(t.own,"Memnite")
            assert mine["tapped"]
        if activation:
            if spec.get("precombat"):
                t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2")
                assert key(source) not in t.options
                t.forward(lambda:t.seat==1 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                assert key(source) not in t.options
                turn+=2
                main(t,turn)
            pay(t,mana or ("G" if selector=="Land" and "Untap" in actions else ""))
            prior=t.own
            t.choose(key(source))
            if untap_cost and group:
                assert not permanent(t.own,name)["tapped"]
            if group:
                check_payment(t,name,spec,prior)
                return check_extended(t,name,spec,False)
            assert t.request["kind"]=="InputSelectTargets" and t.request["abilityKind"]=="ability"
            assert t.request["message"]==t.request["abilityText"]==spec["cost"]+"："+spec["trigger"]
            t.choose("card:999999",reject=True)
            t.choose("cancel")
            assert not t.view["stackCount"] and permanent(t.own,name)["tapped"]==untap_cost
            for field in ("manaPool","graveyardCards","battlefield"):
                assert t.own[field]==prior[field], field
            t.choose(key(source))
        else:
            pay(t,colors)
            prior=t.own
            if spec.get("landFace"):
                from spell_land_checks import cast
                cast(t,name,spec)
            else:
                t.use("hand",name)
                if spec.get("cycling") and t.request["kind"]=="dialog":
                    assert t.request["options"][0]["castingFace"]["printingKey"]==KEYS[name]
                    t.choose("choice:0")
        if entry:
            spell,=t.view["stackItems"]
            assert spell["kind"]=="spell" and spell["source"]["printingKey"]==KEYS[name]
            t.forward(lambda:t.request["kind"]=="InputSelectTargets" or
                      t.view["stackCount"] and t.view["stackItems"][0]["kind"]=="trigger")
            if group or player and t.view["stackCount"]:
                return check_extended(t,name,spec,player)
            if not t.view["stackCount"]:
                check_choice(t,spec["trigger"])
        elif not activation:
            if group:
                return check_extended(t,name,spec,False)
            assert t.request["kind"]=="InputSelectTargets" and t.request["abilityKind"]=="spell"
            assert t.request["message"]==t.request["abilityText"]==spec["trigger"]
            assert "cancel" in t.options
            t.choose("card:999999",reject=True)
        their=permanent(t.opp,opponent)
        if selector in ("Island.OppCtrl,Swamp.OppCtrl","Creature.withDefender","Equipment","Creature.withHorsemanship"):
            dest=their if opponent=="Island" else mine
            if not t.view["stackCount"]:
                assert key(dest) in t.options
                t.choose(key(dest))
            return check_result(t,name,spec,int(dest==their),dest,None)
        if player and spec.get("exileDying"):
            assert {"player:1","player:2",key(their),key(mine)} <= set(t.options)
            t.choose(key(their))
            return check_result(t,name,spec,1,their,None)
        if player:
            assert ("player:1" in t.options)==(not selector.startswith("Opponent"))
            assert (key(their) in t.options)==(selector=="Any")
            t.choose("player:2")
            if activation or spec.get("randomDiscard"):
                check_payment(t,name,spec,prior,"player:2")
            return check_extended(t,name,spec,True)
        automatic=entry and t.view["stackCount"]
        land=permanent(t.own,"Mana Confluence")
        if not automatic:
            assert (key(their) in t.options)==(not own_only and (helper=="Memnite" or asymmetric) and selector!="Land.nonBasic")
            assert (key(mine) in t.options)==(selector not in ("Land.nonBasic","Land","Enchantment","Creature.OppCtrl","Permanent.nonLand+OppCtrl","Artifact.nonCreature"))
            assert (key(land) in t.options)==(selector in ("Land","Permanent","Permanent.Other","Permanent.YouOwn","Permanent.YouCtrl","Creature,Land","Artifact,Creature,Land","Artifact,Land","Land,Creature.nonBlack","Land.nonBasic","Artifact.YouCtrl,Creature.YouCtrl,Land.YouCtrl"))
        index=int(spec.get("exileDying",False) or selector in ("Land","Creature.OppCtrl","Permanent.nonLand+OppCtrl") or bool(actions & {"Destroy","Exile","Bounce","Top"}) or spec.get("payment","").startswith("Sac"))
        dest=(mine,their)[index]
        if own_only or helper!="Memnite":
            index,dest=0,mine
        if selector=="Land.nonBasic":
            index,dest=0,land
        if activation and selector=="Land" and "Untap" in actions:
            index,dest=0,land
            assert dest["tapped"]
        if not automatic:
            t.choose(key(dest))
        if spec.get("randomDiscard") and not activation:
            check_payment(t,name,spec,prior)
        if activation:
            if lose_aura:
                # Sacrificing Holy Strength's host invalidates the only target.
                old_count=len(t.opp["graveyardCards"])
                t.choose(key(mine))
                t.choose("ok")
                for view in t.frame["views"]:
                    item,=view["stackItems"]
                    assert item["targets"][0]["id"]==dest["id"]
                    assert view["players"][0]["graveyardCards"][-1]["name"]=="Memnite"
                    assert view["players"][1]["graveyardCards"][-1]["name"]==opponent
                finish_targets(t,spec)
                assert len(t.opp["graveyardCards"])==old_count+1 and permanent(t.own,name)["tapped"]
                return
            check_payment(t,name,spec,prior,key(dest))
        check_result(t,name,spec,index,dest,source if activation else None)
        if "SkipNextUntap" in actions:
            main(t,turn+2)
            assert permanent(t.own,"Memnite")["tapped"]
            main(t,turn+4)
            assert not permanent(t.own,"Memnite")["tapped"]


def check_result(t,name,spec,index,dest,source):
    entry=spec["event"] in ("target_enter","target_death")
    activation=spec["event"]=="target_activate"
    selector=spec["target"]
    sacrifice=spec.get("sacrifice",False)
    ops=spec["ops"]
    actions={op for op,_,_ in ops}
    before=t.view["players"]
    for view in t.frame["views"]:
        item,=view["stackItems"]
        assert item["kind"]==("trigger" if entry else "ability" if activation or spec["event"]=="bloodrush" else "spell")
        if sacrifice:
            own=view["players"][0]
            assert all(c["id"]!=source["id"] for c in own["battlefield"])
            assert [c["printingKey"] for c in own["graveyardCards"]]==[KEYS[name]]
        elif activation and not (spec.get("payment")=="Sac<1/Creature>" and selector in ("Enchantment","Creature.withFlying")):
            assert permanent(view["players"][0],name)["tapped"]==("{T}" in spec["cost"] or source["tapped"] and "{Q}" not in spec["cost"])
        assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
        target,=item["targets"]
        assert target["id"]==dest["id"] and target["card"]["name"]==dest["name"]
    finish_targets(t,spec)
    life=sum(x if op=="GainLife" else -x if op=="LoseLife" else 0 for op,x,_ in ops)
    draw=sum(x for op,x,_ in ops if op=="Draw")
    power,tough=(sum(o[i] for o in ops if o[0] in ("Pump","PutCounter")) for i in (1,2))
    if "PowerCounters" in actions:
        power=tough=dest["power"]
    if "ManaTough" in actions:
        assert dest["name"]=="Maritime Guard"
        tough=2
    if "ColorBoost" in actions:
        assert dest["name"]=="Watchwolf"
        power=tough=4
    if "ScalePower" in actions or "ScaleBoth" in actions:
        power+=dest["power"]
        if "ScaleBoth" in actions:
            tough+=dest["power"]
    for view in t.frame["views"]:
        own=view["players"][0]
        assert own["handCount"]==before[0]["handCount"]+draw+int(index==0 and "Bounce" in actions)
        if sacrifice:
            assert any(c["printingKey"]==KEYS[name] for c in own["graveyardCards"])
        assert own["libraryCount"]==before[0]["libraryCount"]-draw+int(index==0 and "Top" in actions)
        assert own["life"]==before[0]["life"]+life
        player=view["players"][index]
        found=[c for c in player["battlefield"] if c["id"]==dest["id"]]
        damage=dest["damage"]+sum(x for op,x,_ in ops if op=="DealDamage")
        if "SelfDamage" in actions:
            damage+=dest["power"]
        if actions & {"Top","Bounce","Exile","Destroy"} or (damage or tough<0) and damage>=dest["toughness"]+tough:
            assert not found
            field=("libraryCount" if "Top" in actions else "exileCount" if "Exile" in actions
                   else "handCount" if "Bounce" in actions else "graveyard")
            if spec.get("exileDying"):
                assert player["exileCount"]==before[index]["exileCount"]+1
                assert player["graveyardCards"]==before[index]["graveyardCards"]
            elif field=="graveyard":
                # A player can already have discarded to hand size during setup.
                # Preserve every old object and assert exactly the new deaths.
                old={c["id"]:c["name"] for c in before[index]["graveyardCards"]}
                grave={c["id"]:c["name"] for c in player["graveyardCards"]}
                assert old.items() <= grave.items()
                expected=[dest["name"]]
                if index==0 and not entry and not activation:
                    expected.append(name)
                assert sorted(grave[i] for i in grave.keys()-old.keys())==sorted(expected)
            else:
                assert player[field]==before[index][field]+1
        else:
            current,=found
            if selector!="Land":
                expected=(dest["power"]+power,dest["toughness"]+tough)
                if "SwapPT" in actions:
                    assert expected[0]!=expected[1]
                    expected=expected[::-1]
                assert (current["power"],current["toughness"])==expected
                assert current["damage"]==damage
            assert current["tapped"]==("Tap" in actions or dest["tapped"] and "Untap" not in actions)
            grants=actions-{"PowerCounters","ManaTough","ColorBoost","SelfDamage","SwapPT","Pump","PutCounter","Untap","Tap","GainLife","LoseLife","Draw","DealDamage"}
            assert set(current["keywords"])==set(dest["keywords"])|displayed_grants(grants)


def permanent_match(name,spec,colors):
    mana=spec["event"]=="mana_source"
    sample="Universal Automaton"
    with table({name:12,sample:4,"Mana Confluence":44},1,life=40) as t:
        t.use("hand","Mana Confluence")
        pay(t,"G")
        t.use("hand",sample)
        main(t,1)
        old=permanent(t.own,sample)
        for i in range(max(1,len(colors)-1)):
            turn=3+2*i
            main(t,turn)
            if i+1<len(colors):
                t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["source"]["printingKey"]==KEYS[name] and not item["targets"]
        main(t,turn)
        source=permanent(t.own,name)
        if mana:
            if spec["creature"]:
                assert key(source) not in t.options
                main(t,turn+2)
            assert not any(t.own["manaPool"])
            for color in "WUBRG" if spec["target"]=="Any" else spec["target"]:
                t.use("battlefield",name)
                if spec["target"]=="Any":
                    assert set(t.options.values())=={"{"+c+"}" for c in "WUBRG"}|{"取消"}
                    t.choose("cancel")
                    assert not permanent(t.own,name)["tapped"] and not any(t.own["manaPool"])
                    t.use("battlefield",name)
                    t.color(color)
                assert not t.view["stackCount"] and permanent(t.own,name)["tapped"]
                assert t.own["manaPool"]==[int(c==color) for c in "WUBRGC"]
                assert key(source) not in t.options
                t.choose("undo-mana")
                assert not permanent(t.own,name)["tapped"] and not any(t.own["manaPool"])
        else:
            current=permanent(t.own,sample)
            power,tough,keys=old["power"],old["toughness"],set(old["keywords"])
            for op,x,y in spec["ops"]:
                if op=="Boost":
                    power+=x
                    tough+=y
                else:
                    keys.add(op.upper().replace(" ","_"))
            assert (current["power"],current["toughness"],set(current["keywords"]))==(power,tough,keys)


def modular_match(name,spec,colors):
    event=spec["event"]
    if event=="zone_batch":
        from zone_batch_checks import check
        return check(name,spec,[c[0] for c in colors])
    if event=="combat_batch":
        from combat_batch_checks import check
        return check(name, spec, colors)
    if event=="limited_window":
        from limited_window_checks import check
        return check(name, spec, colors)
    if event=="land_mana":
        from land_mana_checks import check
        return check(name,spec)
    if event=="zone_windows":
        from branches105_checks import check
        return check(name,spec,colors)
    if event=="more_actions":
        from mix104_checks import check
        return check(name,spec,colors)
    if event=="branches103":
        from actions103_checks import check
        return check(name,spec,colors)
    if event=="combined102":
        from skills102_checks import check
        return check(name,spec,colors)
    if event=="timed_mana":
        from alternatives101_checks import timed
        return timed(name,spec,colors)
    if event=="cast_timing":
        from alternatives101_checks import check
        return check(name,spec,colors)
    if event=="extra_payment":
        from upkeep100_checks import additional
        return additional(name,spec,colors)
    if event=="upkeep_cost":
        from upkeep100_checks import check
        return check(name,spec,colors)
    if event=="keyword_choice":
        from events99_checks import check
        return check(name,spec,colors)
    if event=="costed_mana":
        from complex_mana_checks import check
        return check(name,spec,colors)
    if event=="nonland":
        from batch76_smoke import check_nonland
        return check_nonland(name,spec,colors)
    if event in ("mana_source","continuous"):
        return permanent_match(name,spec,colors)
    if spec["ops"][0][0]=="Recover":
        return recovery_match(name,spec,colors)
    if event in ("target_spell","target_enter","target_activate"):
        return targeted_match(name,spec,colors)
    follow={
        "dies_self":("Murder","GBB"), "gain":("Revitalize","GW"),
        "cast_enchantment":("Glorious Anthem","GWW"),
        "cast_noncreature":("Dark Ritual","B"), "cast_spell":("Dark Ritual","B"),
        "cast_all":("Memnite",""),"cast_artifact":("Memnite",""),"cast_creature":("Memnite",""),
        "enter_ally":("Memnite",""), "enter_mine":("Memnite",""), "enter_other":("Memnite",""),
    }.get(event)
    duel = event in ("blocks", "blocked") or (event.startswith("dies_") and event!="dies_self")
    assist = event=="taps" and "Vigilance" in spec["keys"]
    pool={name:12}
    if duel and event.startswith("dies_"):
        pool["Memnite"]=4
    if assist:
        pool["Halo Hopper"]=4
    if follow:
        pool[follow[0]]=4
    pool["Mana Confluence"]=60-sum(pool.values())
    with table(pool,1,life=40,opponent={"Memnite":60} if duel else None) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["source"]["printingKey"]==KEYS[name]
        if event=="spell":
            return resolve_module(t,name,spec)
        if event=="enter_self" or event=="enter_mine" and spec["creature"]:
            resolve_module(t,name,spec)
        else:
            main(t,turn)
        source=permanent(t.own,name)
        assert source["printingKey"]==KEYS[name]
        assert set(source["keywords"])=={k.upper().replace(" ","_") for k in spec["keys"]}
        if event=="upkeep":
            return resolve_module(t,name,spec)
        if duel:
            # Force a real block. For death triggers trade two other creatures.
            ours=source
            if event.startswith("dies_"):
                t.use("hand","Memnite")
                main(t,turn)
                ours=permanent(t.own,"Memnite")
            t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1"
                      and not t.view["stackCount"])
            play_other(t,"Memnite")
            main(t,turn+2)
            theirs=permanent(t.opp,"Memnite")
            seat=2 if event=="blocks" else 1
            attacker,blocker=(theirs,ours) if seat==2 else (ours,theirs)
            t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==seat)
            t.choose(f"attack:{attacker['id']}:player:{3-seat}")
            t.choose("ok")
            t.forward(lambda:t.request["kind"]=="InputBlock")
            t.choose(f"block:{blocker['id']}:{attacker['id']}")
            t.choose("ok")
            return resolve_module(t,name,spec)
        if assist:
            main(t,turn+2)
            pay(t,"GG")
            t.use("hand","Halo Hopper")
            t.choose(key(source))
            t.choose("ok")
            return resolve_module(t,name,spec)
        if event in ("attack","taps") and "Vigilance" not in spec["keys"]:
            main(t,turn+2)
            t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
            t.choose("attack:"+str(source["id"])+":player:2")
            t.choose("ok")
            return resolve_module(t,name,spec)
        if event=="enter_land":
            main(t,turn+2)
            t.use("hand","Mana Confluence")
            return resolve_module(t,name,spec)
        if follow:
            card,cost=follow
            for i in range(max(1,len(cost)-len(colors))):
                turn+=2
                main(t,turn)
                if len(cost)>len(colors)+i:
                    t.use("hand","Mana Confluence")
            pay(t,cost)
            t.use("hand",card)
            if event=="dies_self":
                t.choose("card:"+str(source["id"]))
            return resolve_module(t,name,spec)
        if event not in ("enter_self","enter_mine"):
            raise AssertionError(f"No protocol scenario for {event}")


def check_entry(name, spec):
    if 17820 <= spec.get("fixture", 0) < 34662:
        from zenith_protocol import check
        return check(name, spec)
    if 14895 <= spec.get("fixture", 0) < 17820:
        from zenith_protocol import check
        return check(name, spec)
    if 14376 <= spec.get("fixture", 0) < 14895:
        from aurora_protocol import check
        return check(name, spec)
    if 14153 <= spec.get("fixture", 0) < 14376:
        from dawn_protocol import check
        return check(name, spec)
    if 12680 <= spec.get("fixture", 0) < 14153:
        from lunar_protocol import check
        return check(name, spec)
    if 12041 <= spec.get("fixture", 0) < 12680:
        from importlib import import_module
        return import_module("solar_" + spec["lane"] + "_protocol").check(name, spec)
    if 11198 <= spec.get("fixture", 0) < 12041:
        from importlib import import_module
        return import_module("orbit_" + spec["lane"] + "_protocol").check(name, spec)
    if 10698 <= spec.get("fixture", 0) < 11198:
        from importlib import import_module
        return import_module("pulse_" + spec["lane"] + "_protocol").check(name, spec)
    if 8950 <= spec.get("fixture", 0) < 10698:
        from importlib import import_module
        return import_module("nova_" + spec["lane"] + "_protocol").check(name, spec)
    if 7500 <= spec.get("fixture", 0) < 8950:
        from importlib import import_module
        return import_module("delta_" + spec["lane"] + "_protocol").check(name, spec)
    if 7000 <= spec.get("fixture", 0) < 7500:
        from importlib import import_module
        return import_module("river_" + spec["lane"] + "_protocol").check(name, spec)
    if 6500 <= spec.get("fixture", 0) < 7000:
        from importlib import import_module
        return import_module("brook_" + spec["lane"] + "_protocol").check(name, spec)
    if 6000 <= spec.get("fixture", 0) < 6500:
        from importlib import import_module
        return import_module("tide_" + spec["lane"] + "_protocol").check(name, spec)
    if 5000 <= spec.get("fixture", 0) < 5500:
        from importlib import import_module
        return import_module("crest_" + spec["lane"] + "_protocol").check(name, spec)
    if spec.get("target") == "cost192":
        import cost_profiles
        import leap_static_protocol
        assert spec["lane"] == "spell_cost" and spec["fixture"] == cost_profiles.cases()[name]["seq"]
        return leap_static_protocol.check(name, spec)
    if spec.get("lane") in ("cast", "tap", "trigger", "static", "arrival") and 4000 <= spec.get("fixture", 0) < 4500:
        from importlib import import_module
        return import_module("leap_" + spec["lane"] + "_protocol").check(name, spec)
    if spec.get("lane") in ("cast", "tap", "trigger", "static") and spec.get("fixture", 0) >= 3500:
        from importlib import import_module
        return import_module("stride_" + spec["lane"] + "_protocol").check(name, spec)
    if spec.get("lane") in ("cast", "tap", "trigger", "static") and spec.get("fixture", 0) >= 3000:
        from importlib import import_module
        return import_module("surge_" + spec["lane"] + "_protocol").check(name, spec)
    if spec.get("lane") in ("use", "move", "turn", "spell"):
        from importlib import import_module
        return import_module("burst_" + spec["lane"] + "_protocol").check(name, spec)
    if spec.get("lane"):
        from wave_protocol import check_wave
        return check_wave(name, spec)
    import entry_profiles
    case = entry_profiles.cases().get(name) or entry_profiles.triggers()[name]
    assert case["seq"] == spec["fixture"]
    symbols = dict(Plains="W", Island="U", Swamp="B", Mountain="R", Forest="G")
    colors = [symbols[x] for x in case["fixture"]["players"][0]["battlefield"][:case["cost"]]]
    with table({name:12, "Mana Confluence":48}, 1, life=40) as t:
        for i in range(len(colors)):
            main(t, 1+2*i)
            t.use("hand", "Mana Confluence")
        pay(t, colors)
        before = (t.own["handCount"], t.own["libraryCount"])
        card = t.use("hand", name)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
        # A normal shuffled game may have no legal targets or produce different
        # choices from the deterministic effect/AI tests. Resolve all prompts.
        for _ in range(48):
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                if case["seq"] in (245, 33):  # Wurm / Colossus, only available target
                    assert t.own["libraryCount"] == before[1] + 1
                elif case["seq"] in (375, 250, 20, 489, 416):
                    assert t.own["handCount"] == before[0] and any(c["name"] == name for c in t.own["hand"])
                elif name=="Nulltread Gargantuan":
                    assert t.own["libraryCount"] == before[1] + 1
                elif name=="Accursed Marauder" or case["seq"] in (425, 36, 357, 299, 317, 381, 157, 64, 495, 390, 410, 122, 401, 465, 347, 270):
                    assert name in t.own["graveyard"]
                else:
                    assert any(c["printingKey"] == card["printingKey"] for c in t.own["battlefield"])
                return
            assert t.options, t.request
            option = next((x for x in ("ok", "confirm-cards", "choice:0") if x in t.options), None)
            if option is None:
                option = next(o["id"] for o in t.request["options"] if not o.get("selected"))
            t.choose(option)
        raise AssertionError((name, t.request["kind"], t.options))


def check(name, spec):
    if spec["kind"] == "Entry":
        return check_entry(name, spec)
    lines = spec["lines"]
    cost = lines[0].split(":")[1].split()
    colors = [s for s in cost if not s.isdigit()] + ["G"] * (int(cost[0]) if cost[0].isdigit() else 0)
    kind = spec["kind"]
    if spec.get("composed") and any(len(x)>1 for x in colors):
        for side in (0,-1):
            modular_match(name,spec,[x[side] for x in colors])
        return
    if spec.get("target","").startswith("Yard:"):
        from yard_checks import check as yard
        return yard(name,spec,colors)
    if spec.get("event") == "scenarios171":
        from scenarios171_checks import check as reviewed_paths
        return reviewed_paths(name,spec,[c[0] for c in colors])
    if spec.get("event") == "pairs168":
        from pairs168_checks import check as combined
        return combined(name,spec,[c[0] for c in colors])
    if spec.get("event") == "pairs167":
        from pairs167_checks import check as paired
        return paired(name,spec,[c[0] for c in colors])
    if spec.get("event") == "single166":
        from single166_checks import check as single
        return single(name,spec,colors)
    if spec.get("event") == "review165":
        from review165_checks import check as reviewed
        return reviewed(name,spec,colors)
    if spec.get("event") == "dig_wave":
        from dig_wave_checks import check as dig
        return dig(name,spec,colors)
    if spec.get("event") == "range_spell":
        from range_spell_checks import check as ranged
        return ranged(name, spec, colors)
    if spec.get("event") == "search_wave":
        from search_wave_checks import check as search
        return search(name,spec,[x[0] for x in colors])
    if spec.get("event") == "flashback_spell":
        from flashback_spell_checks import check as check_flashback
        return check_flashback(name, spec, colors)
    if spec.get("event") == "token_event":
        from token_event_checks import check as check_token
        return check_token(name, spec, colors)
    if kind=="Modular" and spec.get("target","").startswith("Frontier"):
        from frontier_checks import check as frontier
        return frontier(name,spec,colors)
    if kind == "StaticScope":
        from scope_checks import check as scope
        return scope(name, spec, colors)
    if kind == "CreatureAura":
        from aura_checks import check as enchant
        return enchant(name, spec, colors)
    if kind=="Modular":
        if spec.get("cycling"):
            from casting_variant_checks import cycle
            cycle(name,spec)
        if spec.get("event") == "target_death":
            from death_target_checks import check as death_target
            return death_target(name,spec,[c[0] for c in colors])
        if spec.get("event")=="target_activate":
            from activation_cost_checks import check as pay_check
            if re.search(r"\{[WUBRG]/[WUBRG]\}",spec["cost"]):
                targeted_match(name,spec,[s[-1] for s in colors],second_color=True)
            colors=[s[0] for s in colors]
            if (spec.get("paymentCount",1)>1 or
                spec.get("payment") in {"Sac<1/Human>","Sac<1/Enchantment>","Sac<1/Swamp>",
                                        "Sac<1/Forest>","Sac<1/Elemental>","tapXType<1/Dwarf>"} or
                spec.get("precombat") and spec["target"].startswith("Creature.tapped") or
                spec["target"] in ("Land","Creature") and spec.get("payment")=="Sac<1/Goblin>" or
                spec.get("payment")=="tapXType<1/Creature>" and "{T}" in spec["cost"]):
                return pay_check(name,spec,colors)
        from target_chain import COMBAT_TARGETS
        from combat_target_checks import EXTRA_WINDOWS
        if spec.get("event") in ("target_spell","target_enter") and not spec.get("landFace") and any(len(c)>1 for c in colors):
            for color in (0,-1):
                payment=[c[color] for c in colors]
                if spec["target"] in COMBAT_TARGETS:
                    from combat_target_checks import check as combat_target
                    combat_target(name,spec,payment)
                else:
                    targeted_match(name,spec,payment)
            return
        if spec.get("target") in COMBAT_TARGETS or spec.get("target") in EXTRA_WINDOWS:
            from combat_target_checks import check as combat_target
            return combat_target(name,spec,colors)
        if spec.get("event") == "repeat_token":
            from combat_window_checks import repeat_token
            return repeat_token(name, spec, colors)
        if spec.get("event") == "combat_window":
            from combat_window_checks import check as window
            return window(name, spec, colors)
        if spec.get("event") in ("channel","special_land"):
            from land_wave_checks import channel, special
            return (channel if spec["event"]=="channel" else special)(name,spec["target"])
        if spec.get("landFace"):
            import land_wave, land_wave_checks
            from spell_land_checks import front, land
            land(name,spec["landFace"])
            if name in land_wave.CASES:
                return land_wave_checks.front(name,spec,colors)
            if spec.get("frontCase"):
                return front(name,spec,colors)
        if spec.get("requires"):
            colors=[s[0] for s in colors]
            modular_match(name,spec,colors)
            if spec["auto"] and not spec.get("blockRequirement"):
                check_keyword_attack(name,spec,colors)
            return
        return modular_match(name,spec,colors)
    check_keyword_attack(name,spec,colors)


def check_keyword_attack(name,spec,colors):
    lines=spec["lines"]
    kinds=set(spec.get("auto",[spec["kind"]]))
    with table({name:12, "Mana Confluence":48}, 1) as t:
        for i in range(len(colors)):
            main(t, 1+2*i)
            t.use("hand", "Mana Confluence")
        pay(t,colors)
        t.use("hand", name)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
        main(t, 1+2*len(colors))
        c = permanent(t.own,name)
        assert [c["power"],c["toughness"]] == list(map(int,lines[2][3:].split("/")))
        assert c["printingKey"] == KEYS[name]
        expected={k.split(":")[0].split(" from ")[0].upper().replace(" ","_") for k in spec["keys"]}
        expected -= {"SOULSHIFT","FABRICATE","MORPH","MEGAMORPH"}
        assert set(c["keywords"]) == expected, (expected,c["keywords"])
        numbers={}
        for kind in kinds & NUMBERED:
            keys=spec["keys"] if "auto" in spec else [l[2:] for l in lines if l.startswith("K:")]
            marker, = [k.upper() for k in keys if k.startswith(kind+":")]
            numbers[kind]=int(marker.split(":")[1])
            assert marker in c["currentKeywordDetails"]
            assert c["originalKeywordDetails"] == c["currentKeywordDetails"]
        if "Defender" in spec["keys"]:
            return
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack:"+str(c["id"])+":player:2")
        t.choose("ok")
        if kinds & {"Exalted","Renown"}:
            t.forward(lambda:t.view["stackCount"]>0)
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["kind"]=="trigger" and item["source"]["id"]==c["id"]
                tag="EXALTED" if "Exalted" in kinds else "RENOWN"
                assert item["description"] == spec.get("triggerTexts",{}).get(tag,spec["trigger"])
        main(t, 3+2*len(colors))
        power = c["power"] + ("Exalted" in kinds)
        hits = (1 + ("Double Strike" in spec["keys"])) if power else 0
        poison = power if "Infect" in kinds else numbers.get("Toxic",0)
        for view in t.frame["views"]:
            opponent = view["players"][1]
            assert opponent["life"] == 20 - (0 if "Infect" in kinds else power*hits)
            assert sum(x["count"] for x in opponent["counters"] if x["kind"]=="POISON") == poison * hits
        if "Renown" in kinds:
            assert permanent(t.own,name)["power"] == power + numbers["Renown"]


if __name__ == "__main__":
    trial = json.loads(Path(os.environ.get("MTGB_SA_TRIAL",APPROVED)).read_text(encoding="utf8"))
    if not trial["cards"] or trial["cards"].keys()!=trial["checks"].keys():
        raise ValueError("Missing profile evidence")
    jobs=int(os.environ.get("MTGB_SA_PROFILE_JOBS",min(os.cpu_count() or 1,4)))
    start=monotonic()
    checkpoint = None
    checkpoint_path = os.environ.get("MTGB_SA_PROFILE_CHECKPOINT")
    if checkpoint_path:
        from validate_runtime import ProfileCheckpoint, profile_identity
        inputs = (Path(os.environ.get("MTGB_SA_TRIAL", APPROVED)).resolve(strict=True),
                  Path(os.environ["MTGB_SA_WORKER"]).resolve(strict=True), Path(__file__).resolve().parent)
        checkpoint = ProfileCheckpoint(Path(checkpoint_path), profile_identity(*inputs), trial["checks"])
    failures=run_profiles(prioritize_profiles(trial["checks"]),check,jobs,checkpoint)
    if checkpoint and profile_identity(*inputs) != checkpoint.identity:
        raise ValueError("Profile validation inputs changed during execution")
    for name,detail in failures:
        print("FAILED_PROFILE\t"+name,detail,sep="\n",flush=True)
    failed=[name for name,_ in failures]
    print(f"Profile sessions {jobs}, elapsed {monotonic()-start:.2f}s",flush=True)
    print("Profiles",len(trial["cards"]),"failed",failed,flush=True)
    if failed:
        raise SystemExit(1)
