"""Two real decks, with counterspells played on the opposing priority window."""
from delta_spell_protocol import LAND, ROCK, KEYS, table, advance, main, play_other, pay, mana_colors

HELP = {
    8117:"Captivating Cave", 8144:ROCK, 8119:"Runeclaw Bear", 8130:"Shock", 8167:"Shock", 8170:"Shock", 8199:"Shock",
    8224:"Storm Crow", 8226:"Rumbling Baloth",
}
ALLIES = {8126,8136,8148,8156,8163,8171,8173,8185,8188,8192,8202,8216,8227,8231}
ATTACK = {8179,8198,8207,8231}
FOES = {
    "Runeclaw Bear":("Forest",2), "Dark Ritual":("Swamp",1), "Accursed Spirit":("Swamp",4),
    "Opt":("Island",1), "Shock":("Mountain",1), "Elite Vanguard":("Plains",1),
    "Think Twice":("Island",3), "Hedron Archive":("Island",5), "Rumbling Baloth":("Forest",4),
    "Soltari Trooper":("Plains",2), "Suntail Hawk":("Plains",1), "Wind Drake":("Island",3),
}


def respond(t, row, target):
    i, name, foe = row["seq"], row["name"], row["foe"]
    seen = False
    a,b = t.own,t.opp
    before = b["libraryCount"],b["handCount"],a["libraryCount"]
    # A previous cleanup may have discarded a different printing of the same card.
    casualties = b["graveyard"].count(foe)
    original = None
    for _ in range(120):
        if any(x["kind"]=="spell" and x["source"]["name"]==name for x in t.view["stackItems"]):
            for v in t.frame["views"]:
                spell = next(x for x in v["stackItems"] if x["kind"]=="spell" and x["source"]["printingKey"]==KEYS[name])
                if row["counter"]:
                    assert spell["targets"][0]["stackId"]==target
                    old = next(x for x in v["stackItems"] if x["id"]==target)
                    assert old["source"]["printingKey"]==KEYS[foe]
                    original = old["source"]["id"]
            seen = True
        elif seen and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
            for v in t.frame["views"]:
                a,b = v["players"]
                if i==8188:
                    assert name in [c["name"] for c in a["exileCards"]]
                elif i==8215:
                    assert name not in a["graveyard"] and a["libraryCount"]==before[2]+1
                else:
                    assert name in a["graveyard"], (name,a["graveyard"])
                tokens = [c for p in (a,b) for c in p["battlefield"] if c.get("token")]
                assert all(c["tokenSourcePrintingKey"]==KEYS[name] for c in tokens)
                if row["counter"]:
                    produced = {8109:2,8125:3,8150:1,8187:1,8217:2,8222:1}
                    assert len(tokens)==produced.get(i,0)
                    if i in (8111,8176):
                        assert foe in [c["name"] for c in b["exileCards"]]
                    elif i in (8162,8175,8180,8203,8215):
                        assert (b["handCount"]==before[1]+1 if i==8203 else b["libraryCount"]==before[0]+1)
                        assert not any(c["id"]==original for c in b["battlefield"]+b["graveyardCards"])
                    elif i==8158:
                        assert any(c["name"]==foe for c in b["battlefield"]) and b["exileCards"]
                    else:
                        assert foe in b["graveyard"], (foe,b["graveyard"])
                        if foe=="Hedron Archive":
                            assert b["handCount"]==before[1]
                        else:
                            assert b["graveyard"].count(foe)>casualties
                elif i==8110:
                    assert any(c["name"]==foe for c in b["exileCards"])
                elif foe:
                    assert b["graveyard"].count(foe)>casualties
                    assert len(tokens)==int(i==8228)
                else:
                    count = len(tokens)
                    two = {8114,8140,8143,8144,8145,8146,8152,8157,8160,8200,8204,8208,8212}
                    expected = 4 if i in (8133,8225) else 3 if i in (8166,8168) else 2 if i in two else 1
                    assert count==expected,(name,count,expected)
            return
        key = next((k for k,z in t.options.items() if z in ("2","X = 2")),None)
        if target and f"stack:{target}" in t.options:
            t.choose(f"stack:{target}")
        elif key:
            t.choose(key)
        elif "no" in t.options and t.seat==2:
            t.choose("no")
        else:
            advance(t,i)
    raise AssertionError((name,t.request["kind"], t.options))


def check(name, spec):
    import delta_profiles
    row = delta_profiles.cases()[name]
    i, foe = row["seq"], row["foe"]
    assert (spec["fixture"],spec["lane"])==(i,"response")
    land = {8149:"Island",8161:"Forest"}.get(i,LAND)
    helper = HELP.get(i,ROCK)
    pool = {name:10,helper:6,land:44} if i in HELP or i in ALLIES else {name:12,land:48}
    other_land, n = FOES.get(foe,(None,0))
    other = {other_land:36,foe:24} if other_land else {foe or "Island":60}
    if i==8144:
        other = {ROCK:60}
    if i==8210:
        other = {ROCK:20,foe:15,"Forest":25}
    with table(pool,1,life=40,opponent=other) as t:
        card = next(c for c in t.own["hand"] if c["name"]==name)
        assert card["printingKey"]==KEYS[name]
        colors = mana_colors(card,2)
        if i in (8136,8232):
            colors.append("G")
        if i in ALLIES:
            t.use("hand",helper)
            main(t,1)
        turns = max(n,len(colors),row["mana"],4 if i==8158 else 3 if i==8224 else 0)
        if i==8117:
            turns += 1
        for j in range(turns):
            main(t,2*j+1)
            t.use("hand",helper if i==8117 and j==0 else land)
            if i in (8130,8167,8199) and j==0:
                pay(t,["R"])
                t.use("hand",helper)
                t.choose("player:2")
            if i==8224 and j==1:
                pay(t,["G","U"])
                t.use("hand",helper)
            if i==8226 and j==3:
                pay(t,["G"]*4)
                t.use("hand",helper)
            t.forward(lambda:t.seat==2 and t.view["turn"]==2*j+2 and t.view["phase"]=="MAIN1")
            if j<n:
                play_other(t,other_land)
            if (i==8176 and j==1) or (foe=="Hedron Archive" and j==3):
                play_other(t,foe)
        target = None
        if i==8210:
            play_other(t,ROCK)
            t.forward(lambda:t.seat==2 and not t.view["stackCount"])
        # Put a non-mana ability or a flashback spell on the stack.
        if foe=="Hedron Archive" or i==8176:
            zone = "graveyardCards" if i==8176 else "battlefield"
            obj = next(c for c in t.opp[zone] if c["name"]==foe)
            t.choose(f"card:{obj['id']}")
            if foe=="Hedron Archive":
                t.choose("choice:1")
        elif foe:
            play_other(t,foe)
        if row["counter"]:
            if foe=="Shock":
                if i==8191:
                    t.choose("player:1")
                else:
                    c = next(c for c in t.own["battlefield"] if c["name"]==helper)
                    t.choose(f"card:{c['id']}")
            for _ in range(10):
                if t.view["stackCount"]:
                    break
                advance(t,i)
            t.forward(lambda:t.seat==1 and t.view["stackCount"]==1)
            target = t.view["stackItems"][0]["id"]
        elif i in ATTACK:
            t.forward(lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            if i==8231:
                t.forward(lambda:t.request["kind"]=="InputBlock")
                t.choose(next(k for k in t.options if k.startswith("block:")))
                t.choose("ok")
            t.forward(lambda:t.seat==1)
        else:
            turn = 2*turns+1
            main(t,turn)
            if i in (8144,8153,8234):
                discard = ROCK if i==8144 else LAND
                for _ in range(80):
                    if discard in t.own["graveyard"]:
                        break
                    if t.seat==1 and t.request["kind"]=="InputSelectCardsFromList" and "ok" not in t.options:
                        c = next(c for c in t.own["hand"] if c["name"]==discard)
                        t.choose(f"card:{c['id']}")
                    else:
                        advance(t,i)
                assert discard in t.own["graveyard"]
                main(t,t.view["turn"]+1)
            if i in (8119,8170):
                pay(t,["R"] if i==8170 else ["G","G"])
                t.use("hand",helper)
                if i==8170:
                    c = next(c for c in t.opp["battlefield"] if c["name"]==foe)
                    t.choose(f"card:{c['id']}")
                main(t,turn)
        if land==LAND:
            pay(t,colors)
        t.use("hand",name)
        respond(t,row,target)

