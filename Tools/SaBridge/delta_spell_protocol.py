"""Check the printing on both real client stacks and after resolution."""
import re
from evasion_smoke import play_other
from land_smoke import KEYS, table
from wave_protocol import _advance
from brook_spell_protocol import main
from pipeline_smoke import pay

LAND = "Mana Confluence"
ROCK = "Memnite"
MOTH = "Ornithopter"
GRAVE = {
    8237,8245,8257,8258,8261,8268,8271,8292,8296,8298,8307,8316,8321,8334,
    8339,8346,8353,8357,8358,8382,8390,8392,8393,8416,8421,8426,8432,8439,
    8443,8444,8462,8465,8470,8472,8477,8478,8479,8480,8483,8496,8504,8508,
    8518,8522,8524,8525,8559,8560,8569,8573,8607,8619,8625,8626,8630,8634,
    8640,8642,8647,8672,8674,
}
ALLY = {
    8235,8239,8243,8244,8246,8262,8300,8305,8311,8314,8315,8317,8318,8320,8323,
    8341,8345,8351,8365,8369,8371,8374,8399,8408,8419,8423,8437,8450,8464,8498,
    8499,8502,8512,8515,8520,8534,8547,8554,8561,8565,8579,8608,8609,8619,8620,
    8657,8662,8675,
}
EXILE = {8298,8374,8393,8444,8460,8479,8525,8602,8617,8626,8635,8647}
EXTRA = {8359,8466,8402,8620,8500}
RESPONSE = {8291,8332,8400,8474,8542,8544}
ATTACK = {8235,8238,8240,8252,8259,8285,8315,8328,8330,8398,8434,8463,8476,8538,8571,8585,8608}


def mana_colors(card, x):
    """Pay generic mana with green and choose one payable half of each hybrid."""
    colors = []
    for symbol in re.findall(r"\{([^{}]+)\}",card["manaCost"]):
        if symbol.isdigit():
            colors.extend(["G"]*int(symbol))
        elif symbol=="X":
            colors.extend(["G"]*x)
        else:
            colors.append(next(c for c in symbol if c in "WUBRG"))
    return colors


def advance(t, i):
    if i==8602 and t.request["kind"]=="InputSelectCardsFromList":
        options=t.request["options"]
        if sum(bool(c.get("selected")) for c in options)<(2 if t.seat==1 else 1):
            available=[c["id"] for c in options if not c.get("selected") and c["id"].startswith("card:")]
            if available:
                t.choose(available[0])
                return
    if t.request["kind"]=="dialog" and "X" in t.request["message"] and "choice:1" in t.options:
        t.choose("choice:1")
    else:
        _advance(t)


def settle(t, name, i):
    seen=False
    copied=False
    donated=None
    before=None
    for _ in range(100):
        if any(a["source"]["name"]==name and a["kind"]=="spell" for a in t.view["stackItems"]):
            for view in t.frame["views"]:
                spell=next(a for a in view["stackItems"] if a["kind"]=="spell" and a["source"]["printingKey"]==KEYS[name])
                if i==8370:
                    if before is None:
                        before=[p["libraryCount"] for p in view["players"]]
                    if len(view["stackItems"])==3:
                        assert all(item["source"]["printingKey"]==KEYS[name] for item in view["stackItems"])
                        copied=True
                if i==8602 and before is None:
                    before=[(p["libraryCount"],p["handCount"]+len(p["battlefield"])) for p in view["players"]]
                if i in (8362,8675):
                    obj,player=spell["targets"]
                    assert obj["ownerSeat"]==1 and player["playerSeat"]==2
                    donated=obj["id"]
            seen=True
        elif seen and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
            for view in t.frame["views"]:
                p=view["players"][0]
                if i in (8362,8675):
                    assert any(c["id"]==donated for c in view["players"][1]["battlefield"])
                if i==8370:
                    assert copied
                    assert [a-s["libraryCount"] for a,s in zip(before,view["players"])]==[10,5]
                    assert sum(c["name"]==MOTH for c in view["players"][1]["battlefield"])==2
                if i==8602:
                    assert before==[(s["libraryCount"],s["handCount"]+len(s["battlefield"])) for s in view["players"]]
                    assert [len(s["battlefield"]) for s in view["players"]]==[2,1]
                    assert all(c["land"] for s in view["players"] for c in s["battlefield"])
                if i in EXILE:
                    assert any(c["printingKey"]==KEYS[name] for c in p["exileCards"])
                elif i==8354:
                    assert name not in p["graveyard"]
                else:
                    assert name in p["graveyard"],(name,p["graveyard"])
            return
        advance(t,i)
    raise AssertionError((name,t.request["kind"],t.options))


def check(name,spec):
    import delta_profiles
    row=delta_profiles.cases()[name]
    assert (spec["fixture"],spec["lane"])==(row["seq"],"spell")
    i=row["seq"]
    helper=ROCK
    if i in (8298,8393,8444): helper="Shock"
    if i==8465: helper="Divination"
    if i in (8462,8647): helper="Tidehollow Strix"
    if i==8504: helper="Forgotten Cave"
    if i==8672: helper="Changeling Outcast"
    if i==8608: helper="Walking Corpse"
    if i==8500: helper="Think Twice"
    if i in (8359,8466,8402):helper="Shock"
    if i==8399: helper="Arcbound Worker"
    pool={name:10,helper:6,LAND:44} if i in GRAVE or i in ALLY or i in EXTRA else {name:12,LAND:48}
    if i==8619:pool={name:10,ROCK:25,LAND:25}
    if i==8534:pool={name:10,ROCK:40,LAND:10}
    foe=MOTH
    other_land=None
    if i==8602: other_land="Island"
    if i in (8254,8289,8327,8406): foe="Runeclaw Bear";other_land="Forest"
    if i in (8294,8585): foe="Raging Goblin";other_land="Mountain"
    if i in (8337,8349): foe="Storm Crow";other_land="Island"
    if i in (8442,8448): foe="Tidehollow Strix";other_land="Underground Sea"
    if i in (8313,8574,8615,8621): foe="Glorious Anthem";other_land="Plains"
    if i in (8418,8430,8491,8493,8517,8528,8338,8637): foe=ROCK;other_land="Mountain"
    if i in (8495,8516):foe=ROCK
    if i==8562:foe=LAND
    if i in ATTACK and foe==MOTH:foe=ROCK
    if i in RESPONSE:foe="Glacial Ray" if i==8544 else "Shock";other_land="Mountain"
    other={other_land:36,foe:24} if other_land else {foe:60}
    if i==8574:other={"Plains":30,"Glorious Anthem":15,ROCK:15}
    if i==8287:other={"Holy Strength":20,ROCK:10,"Plains":30};other_land="Plains"
    if i==8407:foe=ROCK;other={ROCK:60}
    with table(pool,1,life=40,opponent=other) as t:
        card=next(c for c in t.own["hand"] if c["name"]==name)
        assert card["printingKey"]==KEYS[name]
        colors = mana_colors(card,1)
        if i in ALLY and i not in GRAVE and helper==ROCK and i!=8534:
            t.use("hand",helper)
            main(t,1)
        if i==8656: colors+=["G"]*5
        if i in (8359,8466,8402):colors.append("R")
        if i==8500:colors+=["G","U","G","G","U"]
        if i in (8399,8608):colors.append("B")
        if i==8608:colors.append("G")
        if i==8534:
            for _ in range(4):
                t.use("hand",ROCK)
                main(t,1)
        turns=max(len(colors), 4 if i in (8254,8289) else 3 if other_land else 1)
        for j in range(turns):
            main(t,2*j+1)
            t.use("hand",LAND)
            t.forward(lambda:t.seat==2 and t.view["turn"]==2*j+2 and t.view["phase"]=="MAIN1")
            if other_land and j<4:play_other(t,other_land)
            if i in (8254,8289) and j==1:play_other(t,foe)
            if j+1==turns:
                if i in RESPONSE:
                    play_other(t,foe)
                    for _ in range(12):
                        if t.view["stackCount"]:break
                        advance(t,i)
                    assert t.view["stackCount"]==1
                    t.forward(lambda:t.seat==1 and t.view["stackCount"])
                    pay(t,colors)
                    t.use("hand",name)
                    return settle(t,name,i)
                if i in (8574,8287):
                    play_other(t,ROCK)
                    t.forward(lambda:t.seat==2 and not t.view["stackCount"])
                play_other(t,"Holy Strength" if i==8287 else foe)
                if i==8287:advance(t,i)
                if i in (8284,8502,8572,8495,8516,8359):
                    t.forward(lambda:t.seat==2 and not t.view["stackCount"])
                    play_other(t,foe)
        turn=2*turns+1
        main(t,turn)
        if i in GRAVE:
            # Keep the exact source in hand while discarding the required helper.
            for _ in range(160):
                if helper in t.own["graveyard"]:
                    break
                if t.seat==1 and t.request["kind"]=="InputSelectCardsFromList":
                    use=next((c for c in t.own["hand"] if c["name"]==helper and f"card:{c['id']}" in t.options),None)
                    if use and "confirm-cards" not in t.options and "ok" not in t.options:
                        t.choose(f"card:{use['id']}")
                        continue
                advance(t,i)
            assert helper in t.own["graveyard"],(name,t.options)
            turn=t.view["turn"]+1
            main(t,turn)
            if i==8619:
                t.use("hand",ROCK)
                main(t,turn)
        if i in (8608,8399):
            pay(t,[colors.pop(),colors.pop()] if i==8608 else [colors.pop()])
            t.use("hand",helper)
            main(t,turn)
        if i in ATTACK:
            t.forward(lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            if i in (8235,8315,8608):
                t.forward(lambda:t.request["kind"]=="InputBlock")
                t.choose(next(k for k in t.options if k.startswith("block:")))
                t.choose("ok")
            if i==8463:
                t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2")
            elif i in (8238,8285,8398,8476,8538):
                main(t,turn+2)
            else:
                t.forward(lambda:t.seat==1)
        if i==8620:
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.view["phase"]=="MAIN2")
        if i in (8359,8466,8402):
            pay(t,[colors.pop()])
            t.use("hand",helper)
            if i==8359:t.choose("card:"+str(t.opp["battlefield"][0]["id"]))
            else:t.choose("player:2")
            main(t,turn)
        if i==8500:
            pay(t,colors[-5:-3])
            t.use("hand",helper)
            main(t,turn)
            pay(t,colors[-3:])
            t.use("graveyardCards",helper)
            main(t,turn)
            colors=colors[:-5]
        pay(t,colors)
        assert t.use("hand",name)["id"]==card["id"]
        settle(t,name,i)
