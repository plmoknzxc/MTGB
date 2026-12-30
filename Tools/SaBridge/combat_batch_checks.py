"""Play the reviewed combat/arrival cases through two real protocol seats."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from evasion_smoke import play_other

HELPERS = {
    "Creature.Blue,Creature.Red": ("Fugitive Wizard","U"),
    "Creature.Green,Creature.Blue": ("Fugitive Wizard","U"),
    "Creature.Red,Creature.Green": ("Raging Goblin","R"),
    "Creature.Red,Creature.White": ("Raging Goblin","R"),
    "Creature.White,Creature.Black": ("Eager Cadet","W"),
    "Creature.Black,Creature.Green": ("Typhoid Rats","B"),
    "Creature.nonColorless": ("Eager Cadet","W"),
    "Permanent.Red": ("Raging Goblin","R"),
    "Permanent.Black": ("Typhoid Rats","B"),
    "Creature.Blue+withFlying,Creature.Black+withFlying": ("Flying Men","U"),
    "Creature.powerGE4,Creature.toughnessGE4": ("Steel Leaf Champion","GGG"),
    "Creature.withHorsemanship": ("Wei Scout","GB"),
    "Creature.withDefender": ("Wall of Wood","G"),
    "Equipment": ("Bonesplitter","G"),
    "Djinn,Efreet": ("Universal Automaton","G"),
    "Spirit,Enchantment": ("Universal Automaton","G"),
}


def check(name,spec,colors):
    from pipeline_smoke import pay
    mode=spec["target"]
    defend=mode in ("air","ground","versus")
    arriving=mode in ("arrival","artifact","allCreatures","land","ownLand","newWarrior","newAlly")
    condition=mode in ("twoArtifacts","warrior","powerFour","dinosaur","relic","noReadyLand")
    helper="Ornithopter" if mode=="air" else "Memnite"
    if mode in ("warrior","dinosaur","newWarrior"):
        helper="Universal Automaton"
    if mode=="powerFour":
        helper="Steel Leaf Champion"
    copies=18 if mode in ("battalion","twoArtifacts") else 4
    with table({name:12,helper:copies,"Mana Confluence":48-copies},1,life=40,opponent={helper:60}) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,[sym[0] for sym in colors])
        t.use("hand",name)
        main(t,turn)
        source=permanent(t.own,name)
        assert source["printingKey"]==KEYS[name]
        side=int(defend)
        dest=source
        if helper in ("Universal Automaton","Steel Leaf Champion"):
            turn+=2
            main(t,turn)
            if helper=="Steel Leaf Champion":
                t.use("hand","Mana Confluence")
            pay(t,"G" if helper=="Universal Automaton" else "GGG")
        if arriving:
            if mode in ("land","ownLand"):
                main(t,turn+2)
                t.use("hand","Mana Confluence")
            else:
                t.use("hand",helper)
        else:
            if defend:
                t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,helper)
                main(t,turn+2)
                dest=permanent(t.opp,helper)
            elif mode not in ("solo","attackSelf","noReadyLand"):
                for _ in range(2 if mode in ("battalion","twoArtifacts") else 1):
                    t.use("hand",helper)
                    main(t,turn)
                if mode!="battalion" and not condition:
                    dest=permanent(t.own,helper)
            if mode=="noReadyLand":
                main(t,turn+2)
                pay(t,"G"*len(colors))
            t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==side+1 and t.view["turn"]>turn)
            ids=[dest["id"]]
            if mode=="battalion":
                ids.extend(c["id"] for c in t.own["battlefield"] if c["name"]==helper)
                assert len(ids)==3
            for card in ids:
                t.choose(f"attack:{card}:player:{2-side}")
            t.choose("ok")
        t.forward(lambda:any(x["kind"]=="trigger" and x["source"]["name"]==name for x in t.view["stackItems"]))
        if arriving and mode not in ("land","ownLand","newWarrior","newAlly"):
            dest=permanent(t.own,helper)
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
        life=[player["life"] for player in t.view["players"]]
        power,tough=dest["power"],dest["toughness"]
        keywords=set(dest["keywords"])
        damage=0
        for op,x,y in spec["ops"]:
            if op in ("PutCounter","Pump"):
                power+=x
                tough+=y
            elif op=="SwapPT":
                assert power!=tough
                power,tough=tough,power
            elif op=="SkipNextUntap":
                assert dest["id"]==source["id"]
            elif op=="hit":
                damage+=x
            elif op in ("player","controller"):
                life[int(op=="player")]-=x
            else:
                keywords.add(op.upper().replace(" ","_"))
        t.forward(lambda:not t.view["stackCount"])
        for view in t.frame["views"]:
            assert [p["life"] for p in view["players"]]==life
            seat=view["players"][side]
            if damage and damage>=tough:
                assert dest["name"] in seat["graveyard"]
                assert not any(c["id"]==dest["id"] for c in seat["battlefield"])
            else:
                card,=[c for c in seat["battlefield"] if c["id"]==dest["id"]]
                assert (card["power"],card["toughness"],card["damage"],set(card["keywords"]))==(power,tough,damage,keywords)
        if any(op=="SkipNextUntap" for op,_,_ in spec["ops"]):
            attack_turn=t.view["turn"]
            for offset in (2,4):
                main(t,attack_turn+offset)
                assert permanent(t.own,name)["tapped"]==(offset==2)

