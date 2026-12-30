"""Two-seat prepared copies. All game changes are ordinary worker responses."""
from land_smoke import KEYS, table
from wave_protocol import _advance
from evasion_smoke import play_other
from pipeline_smoke import pay

# The last column is printed notation, preserving hybrids and X on the spell face.
# The preceding columns are payments through actual land color choices at X=2.
PROFILES = (
    ('Abigale, Poet Laureate', 'Heroic Stanza', 'GWB', 'GW', '1 WB'),
    ('Adventurous Eater', 'Have a Bite', 'GGB', 'B', 'B'),
    ('Blazing Firesinger', 'Seething Song', 'GGR', 'GGR', '2 R'),
    ('Bloodline Recollector', 'Ancestral Craving', 'GB', 'B', 'B'),
    ('Blossom-Blessed Angel', 'Seed Suture', 'GGGW', 'G', 'GW'),
    ('Campus Composer', 'Aqueous Aria', 'GGGU', 'GGGGU', '4 U'),
    ('Carnivorous Cultivator', 'Enroot', 'GG', 'G', 'G'),
    ('Cheerful Osteomancer', 'Raise Dead', 'GGGB', 'B', 'B'),
    ('Crescendo Conductor', 'Boltwave', 'GR', 'R', 'R'),
    ('Defacing Duskmage', "Vandal's Edit", 'WB', 'GWB', '1 W B'),
    ('Dirgur Focusmage', 'Braingeyser', 'GGU', 'GGUU', 'X U U'),
    ('Diviner of Victory', 'Unwind History', 'U', 'GU', '1 U'),
    ('Eccentric Pestfinder', 'Turn Stones', 'GGBG', 'BG', 'B G'),
    ('Eiganjo Dynastorian', 'Replenish', 'GGW', 'GGGW', '3 W'),
    ('Elite Interceptor', 'Rejoinder', 'W', 'GW', '1 W'),
    ('Emergency Phytomedic', 'Seed Suture', 'G', 'G', 'GW'),
    ('Emeritus of Abundance', 'Regrowth', 'GGG', 'GG', '1 G'),
    ('Emeritus of Conflict', 'Lightning Bolt', 'GR', 'R', 'R'),
    ('Emeritus of Ideation', 'Ancestral Recall', 'GGGUU', 'U', 'U'),
    ('Emeritus of Truce', 'Swords to Plowshares', 'GWW', 'W', 'W'),
    ('Emeritus of Woe', 'Demonic Tutor', 'GGGB', 'GB', '1 B'),
    ('Encouraging Aviator', 'Jump', 'GGU', 'U', 'U'),
    ('Fatehold Chronologist', 'Peer Review', 'GW', 'GGW', '2 WU'),
    ('Galathul Galecaller', 'Corvid Squall', 'GU', 'GU', '1 U'),
    ('Goblin Glasswright', 'Craft with Pride', 'GR', 'R', 'R'),
    ('Grave Researcher', 'Reanimate', 'GGB', 'B', 'B'),
    ('Hallway Heckler', 'Vicious Verse', 'GGR', 'B', 'BR'),
    ('Harmonized Trio', 'Brainstorm', 'U', 'U', 'U'),
    ('Heartwood Crafter', 'Soul Tether', 'G', 'GGR', '2 RG'),
    ('Honorbound Page', "Forum's Favor", 'GGGW', 'W', 'W'),
    ('Infirmary Healer', 'Stream of Life', 'GG', 'GGG', 'X G'),
    ('Inspired Skypainter', "Maestro's Gift", 'UR', 'GGGUR', '3 U R'),
    ('Jadzi, Steward of Fate', "Oracle's Gift", 'GGU', 'GGGGU', 'X X U'),
    ('Joined Researchers', 'Secret Rendezvous', 'GW', 'GWW', '1 W W'),
    ('Kirol, History Buff', 'Pack a Punch', 'RW', 'GRW', '1 R W'),
    ('Konstrari Improviser', 'Soul Tether', 'GR', 'GGR', '2 RG'),
    ('Landscape Painter', 'Vibrant Idea', 'GU', 'GGGGU', '4 U'),
    ('Leech Collector', 'Bloodletting', 'GB', 'B', 'B'),
    ('Lluwen, Exchange Student', 'Pest Friend', 'GGBG', 'B', 'BG'),
    ('Lorehold Archivist', 'Restore Relic', 'GRW', 'GGRW', '2 R W'),
    ('Maelstrom Artisan', 'Rocket Volley', 'GRR', 'GR', '1 R'),
    ('Naktamun Lorespinner', 'Wheel of Fortune', 'GGR', 'GGR', '2 R'),
    ('Paradox Shaper', 'Omit Variables', 'GU', 'U', 'UB'),
    ('Pigment Wrangler', 'Striking Palette', 'GGGGR', 'R', 'R'),
    ('Pompous Battlemage', 'Improvised Act', 'R', 'R', 'R'),
    ('Prudent Fateseer', 'Peer Review', 'GWW', 'GGW', '2 WU'),
    ('Pyre Rhymer', 'Molten Tide', 'GRR', 'R', 'R'),
    ('Quill-Blade Laureate', 'Twofold Intent', 'GW', 'GW', '1 W'),
    ('Rootha, Ardent Artisan', 'Next Iteration', 'RG', 'GGR', 'X R'),
    ('Sanar, Unfinished Genius', 'Wild Idea', 'UR', 'GGGUR', '3 U R'),
    ('Scathing Shadelock', 'Venomous Words', 'GGGGB', 'B', 'B'),
    ('Scheming Silvertongue', 'Sign in Blood', 'GB', 'BB', 'B B'),
    ('Semester Foreseer', 'Peer Review', 'GGGU', 'GGW', '2 WU'),
    ('Skycoach Conductor', 'All Aboard', 'GGU', 'U', 'U'),
    ('Spellbook Seeker', 'Careful Study', 'GGGU', 'U', 'U'),
    ('Spiritcall Enthusiast', 'Scrollboost', 'GGW', 'GW', '1 W'),
    ('Stensian Sanguinist', 'Exsanguinate', 'GB', 'GGBB', 'X B B'),
    ('Stingerquill Voxmancer', 'Vicious Verse', 'B', 'B', 'BR'),
    ('Striding Shotcaller', 'Run the Play', 'GU', 'GGGU', 'X G U'),
    ('Strife Scholar', 'Awaken the Ages', 'GGR', 'GGGGGR', '5 R'),
    ('Studious First-Year', 'Rampant Growth', 'G', 'GG', '1 G'),
    ('Tam, Observant Sequencer', 'Deep Sight', 'GGGU', 'GU', 'G U'),
    ('Theorix Metamage', 'Omit Variables', 'GGU', 'U', 'UB'),
    ('Variable Chaser', 'Arc of Fortune', 'GGU', 'GGU', '2 U'),
    ('Vastlands Scavenger', 'Bind to Life', 'GGG', 'GGGGG', '4 G'),
    ('Vigorbloom Vanguard', 'Seed Suture', 'GG', 'G', 'GW'),
    ('Void Extrapolator', 'Omit Variables', 'GB', 'U', 'UB'),
    ('Whiplash Wordsmith', 'Vicious Verse', 'GGGB', 'B', 'BR'),
    ('Woodwork Prodigy', 'Soul Tether', 'GGR', 'GGR', '2 RG'),
    ('Yavimaya Bloomsage', 'Channel', 'GGG', 'GG', 'G G'),
    ('Zimone the Calculating', 'Simple Subtraction', 'UB', 'GU', '1 U'),
)
CARDS = {row[0]: i for i, row in enumerate(PROFILES)}
LAND = "Mana Confluence"
ROCK = "Memnite"
PET = "Blood Pet"
NEED_OPPONENT = {11, 19, 40, 70}
ATTACK = {13, 21, 23, 56, 58}
SUPPORT = {
    0: ROCK, 3: "Shrivel", 7: PET, 8: "Oracle of the Alpha", 9: "Ancestral Recall",
    10: "Tidings", 12: "Revitalize", 13: ROCK, 16: PET, 17: ROCK, 23: ROCK, 25: PET,
    21: ROCK, 27: ROCK, 31: ROCK, 34: PET, 37: "Revitalize", 39: PET, 41: ROCK, 43: "Shock",
    44: "Island", 46: "Mountain", 48: "Bone Saw", 49: "Shock", 51: "Revitalize",
    53: ROCK, 55: "Raise the Alarm", 56: ROCK, 58: ROCK, 60: "Forest", 64: ROCK,
    69: "Craw Wurm", 70: "Thought Scour",
}

def _body(player,name):
    return next(c for c in player["battlefield"] if c["name"] == name)

def _priority(t,turn,phase="MAIN1",seat=1):
    _until(t,lambda:t.view["turn"] == turn and t.view["phase"] == phase and t.seat == seat
           and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])

def _until(t,predicate):
    for _ in range(190):
        if predicate():return
        _advance(t)
    raise AssertionError((t.view["turn"],t.view["phase"],t.request["kind"],t.options))

def _face(t, name):
    _, back, _, _, printed=PROFILES[CARDS[name]]
    cost="".join("{"+("/".join(s) if len(s)==2 and s.isalpha() else s)+"}" for s in printed.split())
    seen=[]
    for view in t.frame["views"]:
        p=view["players"][0]
        creature=_body(p,name)
        spell=creature["preparedSpell"]
        assert (creature["printingKey"],spell["printingKey"]) == (KEYS[name], KEYS[name])
        assert spell["stateName"]=="PreparedSpell" and spell["name"]==back
        assert spell["currentRules"] and spell["currentType"] in {"Instant","Sorcery"}
        assert (spell["id"]!=creature["id"] and spell["ownerSeat"]==1 and spell["manaCost"]==cost), spell
        assert spell["zone"]=="Exile" and not any(c["id"]==spell["id"] for c in p["exileCards"])
        seen.append(spell)
    assert seen[0]==seen[1]
    return seen[0]

def _resolve(t, name, spell=None, targets=()):
    seen=False
    for _ in range(96):
        if not seen and any(it["source"]["name"]==name and it["kind"]=="spell" for it in t.view["stackItems"]):
            for view in t.frame["views"]:
                item,=[it for it in view["stackItems"] if it["source"]["name"]==name and it["kind"]=="spell"]
                source=item["source"]
                if spell is not None:
                    for key in ("id","name","printingKey","stateName","currentType","currentRules","manaCost"):
                        assert source[key]==spell[key],(key,source,spell)
                    assert source["zone"]=="Stack" and item["castFrom"]=="Exile"
                    assert item["description"]==spell["currentRules"]
                    assert item["hasXValue"]==("{X}" in spell["manaCost"])
                    if item["hasXValue"]:assert item["xValue"]==2
                    assert item["copied"]
                    assert [o["id"] for o in item["targets"]]==list(targets), item["targets"]
                    assert not any(c.get("preparedSpell",{}).get("id")==spell["id"]
                                   for c in view["players"][0]["battlefield"])
                else:
                    assert source["printingKey"]==KEYS[name]
            seen=True
        elif seen and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
            return
        if seen and t.request["kind"]=="Surveil":
            t.choose(next(key for key in t.options if key.startswith("scry-bottom:")))
        elif (seen and name in {"Demonic Tutor","Enroot","Rampant Growth","Wild Idea","Bind to Life"}
            and t.request["kind"]=="InputSelectCardsFromList"
            and not any(option.get("selected") for option in t.request["options"])):
            t.choose(next(key for key in t.options if key.startswith("card:")))
        else:
            _advance(t)
    raise AssertionError((name,t.options))

def _cast(t,name,mana="",target=None):
    if mana:pay(t,mana)
    t.use("hand",name)
    if target is not None:t.choose(target)
    _resolve(t,name)

def _ready(t,i):
    name,_,front,back,_=PROFILES[i]
    need=max(len(front),len(back),{69:6,10:4,12:2,8:3,37:2,51:2}.get(i,1))
    for j in range(need):
        turn=2*j+1
        _priority(t,turn)
        t.use("hand",LAND)
        if i in {13,21,27,31,41,53,56,58} and j==0:
            count=sum(c["name"]==ROCK for c in t.own["hand"]) if i==41 else (2 if i==27 else 1)
            for _ in range(count):_cast(t,ROCK)
        if i in {7,16,25,34,39} and j<(3 if i in {25,39} else 1):
            _cast(t,PET,"B")
            if i!=34:
                t.use("battlefield",PET)
                _until(t,lambda:t.request["kind"]=="InputPassPriority")
        if j==0 and (i in NEED_OPPONENT or i==3):
            for _ in range(3 if i==3 else 1):
                _priority(t,2,"MAIN1",seat=2)
                play_other(t,LAND if i==40 else ROCK)
    turn=2*need+1
    _priority(t,turn)
    if i==13:
        _cast(t,"Seal of Fire","R")
        t.use("battlefield","Seal of Fire")
        t.choose("player:2")
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
        assert "Seal of Fire" in t.own["graveyard"]
        turn+=2
        _priority(t,turn)
    if i==69:
        _cast(t,"Craw Wurm","GGGGGG")
        turn+=2
        _priority(t,turn)
    if i==48:_cast(t,"Bone Saw")
    _cast(t,name,front)
    source=_body(t.own,name)
    if i in {0,17,41}:
        count={0:1,17:2,41:sum(c["name"]==ROCK for c in t.own["hand"])}[i]
        for _ in range(count):_cast(t,ROCK)
    if i==34:
        t.use("battlefield",PET)
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
        grave=next(c for c in t.own["graveyardCards"] if c["name"]==PET)
        _cast(t,"Raise Dead",target=f"card:{grave['id']}")
    if i==41:
        _priority(t,turn+1,seat=2)
        while t.frame["views"][1]["players"][1]["hand"]:
            play_other(t,ROCK)
            _priority(t,turn+1,seat=2)
    if i==48:
        t.use("battlefield",name)
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
    turn+=2
    _priority(t,turn)
    if i==46:
        t.use("hand","Mountain")
    if i in ATTACK:
        if i==23:_cast(t,ROCK)
        _until(t,lambda:t.request["kind"]=="InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        _priority(t,turn,"MAIN2")
    if i in {3,8,9,10,12,37,51,55,70}:
        helper, mana, target={
            3:("Shrivel","GB",None),8:("Oracle of the Alpha","GGU",None),
            9:("Ancestral Recall","U","player:2"),10:("Tidings","GGUU",None),
            12:("Revitalize","GW",None),37:("Revitalize","GW",None),51:("Revitalize","GW",None),
            55:("Raise the Alarm","GW",None),70:("Thought Scour","U","player:1"),
        }[i]
        _cast(t,helper,mana,target)
        _priority(t,turn+2)
    if i==27:
        t.use("battlefield",name)
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
    if i==61:
        t.use("hand",LAND)
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
    assert _body(t.own,name)["id"]==source["id"]
    return _face(t,name)


def _targets(t,i):
    name=PROFILES[i][0]
    source=_body(t.own,name)["id"]
    if i in {0,1,4,14,15,29,34,47,50,65}:return [source]
    if i in {3,10,18,30,51}:return ["player:1"]
    if i in {17,26,33,57,67}:return ["player:2"]
    if i in {11,19,70}:return [_body(t.opp,ROCK)["id"]]
    if i in {7,16,25,39}:return [next(c["id"] for c in t.own["graveyardCards"] if c["name"]==PET)]
    if i in {21,31,53}:return [_body(t.own,ROCK)["id"]]
    if i==40:return [_body(t.opp,LAND)["id"]]
    if i==55:return [source,next(c["id"] for c in t.own["battlefield"] if c.get("token"))]
    if i==58:return [_body(t.own,ROCK)["id"],source]
    return []


def _effect(t,i,before):
    name=PROFILES[i][0]
    a,b=before
    own,opp=t.own,t.opp
    old,src=_body(a,name),_body(own,name)
    life=own["life"]-a["life"],opp["life"]-b["life"]
    hand=own["handCount"]-a["handCount"],opp["handCount"]-b["handCount"]
    deck=a["libraryCount"]-own["libraryCount"]
    grave=len(own["graveyard"])-len(a["graveyard"])
    new=[c for c in own["battlefield"] if not any(p["id"]==c["id"] for p in a["battlefield"])]
    def stats(c):return c["power"],c["toughness"]
    def grew(c,d,p,v):
        assert stats(d)==(c["power"]+p,c["toughness"]+v), (c,d)
    def created(n,count=1,pt=None,token=True):
        assert len(new)==count and all(c["name"]==n and bool(c.get("token"))==token for c in new),new
        if pt:assert all(stats(c)==pt for c in new),new
        return new[0]
    assert not any(own["manaPool"]) or i==2,own["manaPool"]
    if i in {0,1,4,15,65}:
        grew(old,src,1,1)
        assert life==(int(i!=0),0)
        if i==65:assert "VIGILANCE" in src["keywords"]
    elif i==2:
        assert own["manaPool"]==[0,0,0,5,0,0]
    elif i==3:assert (life,hand,deck)==((-3,0),(3,0),3)
    elif i==5:
        assert "FLYING" in created("Elemental Token",1,(3,3))["keywords"]
    elif i==6:
        assert (deck,grave)==(1,1) and own["graveyard"].count(LAND)==a["graveyard"].count(LAND)+1
    elif i in {7,16}:
        assert (grave,hand)==(-1,(1,0))
        assert sum(c["name"]==PET for c in own["hand"])==1+sum(c["name"]==PET for c in a["hand"])
    elif i in {8,17}:assert life==(0,-3)
    elif i==9:assert (life,hand,deck)==((-2,-2),(2,0),2)
    elif i in {10,36}:assert hand==(2,0) and deck==2
    elif i==11:
        assert hand==(0,1) and not opp["battlefield"] and (deck,grave)==(1,1)
        grew(old,src,1,1)
    elif i in {12,38}:created("Pest Token",1,(1,1))
    elif i==13:
        assert grave==-1
        created("Seal of Fire",token=False)
    elif i==14:assert src["tapped"] and not old["tapped"] and hand==(1,0) and deck==1
    elif i==18:assert hand==(3,0) and deck==3
    elif i==19:
        # The opponent also got an Inkling on entry. Exile only the chosen Memnite.
        rock=_body(b,ROCK)
        ink=_body(b,"Inkling Token")
        assert rock["id"]!=ink["id"] and len(b["battlefield"])==2
        assert [card["id"] for card in opp["battlefield"]]==[ink["id"]]
        assert not b["exileCards"] and [card["name"] for card in opp["exileCards"]]==[ROCK]
        assert life==(0,rock["power"])
    elif i in {20,49}:
        assert hand==(1,0) and deck==1
        if i==49:
            assert sum(c["name"]=="Shock" for c in own["hand"])==1+sum(c["name"]=="Shock" for c in a["hand"])
    elif i==21:
        assert "FLYING" not in _body(a,ROCK)["keywords"] and "FLYING" in _body(own,ROCK)["keywords"]
    elif i in {22,45,52}:
        created("Cadet",1,(3 if i==45 else 2,2))
        assert (deck,grave)==(1,1)
        if i==45:grew(old,src,1,0)
    elif i==23:created("Storm Crow",2,(1,2),False)
    elif i==24:created("Treasure Token")
    elif i==25:
        created(PET,1,(1,1),False)
        assert life==(-1,0) and grave==-1
    elif i in {26,57,67}:
        assert life==(0,-1)
        if i==67:assert {"FLYING","HASTE"}<=set(src["keywords"])
    elif i==27:assert hand==(1,0) and deck==1 and not grave
    elif i in {28,35,68}:assert "Artifact" in created("Heartwood Token")["currentType"]
    elif i in {29,47,50}:
        grew(old,src,2 if i==50 else 1,0)
        assert {29:"FLYING",47:"DOUBLE_STRIKE",50:"DEATHTOUCH"}[i] in src["keywords"]
    elif i==30:assert life==(2,0)
    elif i==31:assert "HASTE" in created(ROCK,1,(1,1))["keywords"]
    elif i==32:created("Fractal Token",2,(2,2))
    elif i==33:assert hand==(3,3) and deck==3
    elif i==34:
        grew(old,src,2,2)
        assert (deck,grave)==(1,1) and "TRAMPLE" in src["keywords"]
    elif i==37:assert life==(0,-2)
    elif i==39:
        created(PET,1,(1,1))
        assert grave==-1 and own["exileCards"][0]["name"]==PET
    elif i==40:assert not opp["battlefield"] and opp["graveyard"].count(LAND)==b["graveyard"].count(LAND)+1
    elif i in {41,63}:
        for player,prev in zip((own,opp),before):
            assert player["handCount"]==7 and prev["libraryCount"]-player["libraryCount"]==7
            assert len(player["graveyard"])-len(prev["graveyard"])==prev["handCount"]
    elif i in {42,62,66}:assert (grave,deck)==(3,3)
    elif i==43:
        _cast(t,"Shock","R","player:2")
        assert t.opp["life"]==opp["life"]-4
    elif i==44:
        assert hand==(0,0) and (grave,deck)==(1,1)
        grew(old,src,1,1)
    elif i==46:
        grew(old,src,1,1)
        t.use("battlefield","Mountain")
        _until(t,lambda:t.request["kind"]=="InputPassPriority" and not t.view["stackCount"])
        assert t.own["manaPool"]==[0,0,0,2,0,0]
    elif i==48:
        assert len(new)==1 and "Artifact" in new[0]["currentType"] and not new[0].get("token"),new
    elif i==51:assert life==(-2,0) and hand==(2,0) and deck==2
    elif i==53:
        assert created(ROCK,1,(1,1),False)["ownerSeat"]==1
        assert _body(a,ROCK)["id"]!=_body(own,ROCK)["id"]
    elif i==54:assert hand==(0,0) and (grave,deck)==(2,2)
    elif i==55:
        grew(old,src,2,2)
        units=[stats(c) for c in own["battlefield"] if c.get("token")]
        assert sorted(units)==[(1,1),(3,3)]
    elif i==56:assert life==(2,-2)
    elif i==58:
        for k in (name,ROCK):
            grew(_body(a,k),_body(own,k),1,1)
            assert "FLYING" in _body(own,k)["keywords"]
        assert hand==(1,0) and deck==1
    elif i==59:created("Spirit Token",2,(2,2))
    elif i==60:assert created("Forest",token=False)["tapped"] and deck==1
    elif i==61:assert hand==(1,0) and deck==1 and life==(1,0)
    elif i==64:
        assert (deck,grave)==(7,6) and len(new)==1
        assert new[0]["creature"] and not new[0].get("token")
    elif i==69:
        source,=[c for c in own["commandCards"] if c["name"]=="Channel"]
        assert source["printingKey"]==KEYS[name]
        t.choose(f"card:{source['id']}")
        assert t.own["life"]==own["life"]-1 and t.own["manaPool"]==[0,0,0,0,0,1]
        _priority(t,t.view["turn"]+2)
        assert all(c["id"]!=source["id"] for c in t.own["commandCards"])
    elif i==70:grew(_body(b,ROCK),_body(opp,ROCK),-3,0)
    else:raise AssertionError(name)


def _play(t,i):
    name,back,front,mana,printed=PROFILES[i]
    spell=_ready(t,i)
    choice=f"card:{spell['id']}"
    source=_body(t.own,name)["id"]
    pay(t,mana[1:] if i==10 else mana)
    before=t.own,t.opp
    requested=_targets(t,i)
    assert choice in t.options and any("\u4e00"<=c<="\u9fff" for c in t.options[choice]),t.options
    assert sum(t.own["manaPool"])==len(mana)-int(i==10)
    last=t.request["requestId"]
    t.choose(choice)
    if "X" in printed:
        assert t.request["sourceCard"]["id"]==spell["id"]
        t.choose(next(k for k,v in t.options.items() if v=="X = 2"))
    for x in requested:
        assert t.request["kind"]=="InputSelectTargets"
        assert t.request["sourceCard"]["id"]==spell["id"]
        t.choose(x if isinstance(x,str) else f"card:{x}")
    _resolve(t,back,spell,[int(x.split(":")[1]) if isinstance(x,str) else x for x in requested])
    for view in t.frame["views"]:
        p=view["players"][0]
        creature=_body(p,name)
        assert creature["id"]==source and not creature.get("preparedSpell")
        assert back not in p["graveyard"]
    assert choice not in t.options
    t.choose(choice,reject=True)
    t.choose(choice,reject=True,stale=last)
    _effect(t,i,before)



_AI_LANDS={57:"Swamp",60:"Forest",18:"Island",65:"Forest",20:"Swamp",2:"Mountain"}


def _ai(i):
    """Turn the seats around. Let the worker play the source, prepare and use the copy."""
    name,back,*_=PROFILES[i]
    bot={_AI_LANDS[i]:47,name:13}
    if i==2:
        # It is only worth casting this ritual when the mana unlocks another spell.
        bot={"Mountain":36,name:12,"Shivan Dragon":12}
    with table({"Island":60},1,life=60,opponent=bot,ai=True) as t:
        played=False
        for _ in range(220):
            assert t.seat==1
            stack=t.view["stackItems"]
            item=stack[0] if stack else None
            if item and item["kind"]=="spell":
                card=item["source"]
                if card["name"]==name:
                    assert item["controllerSeat"]==2 and card["printingKey"]==KEYS[name]
                    played=True
                if card["name"]==back:
                    assert played and item["controllerSeat"]==2 and card["ownerSeat"]==2
                    assert card["printingKey"]==KEYS[name] and card["stateName"]=="PreparedSpell"
                    assert item["castFrom"]=="Exile" and item["copied"] and card["zone"]=="Stack"
                    assert item["description"]==card["currentRules"] and item["description"]
                    targets=item["targets"]
                    before=t.opp
                    human=t.own["life"]
                    _advance(t)
                    diff=before["libraryCount"]-t.opp["libraryCount"]
                    hand=t.opp["handCount"]-before["handCount"]
                    if i==57:
                        assert [x["playerSeat"] for x in targets]==[1]
                        assert t.own["life"]==human-1
                    elif i==18:
                        assert [x["playerSeat"] for x in targets]==[2]
                        assert (diff,hand)==(3,3)
                    elif i==60:
                        assert not targets and diff==1
                        ids={x["id"] for x in before["battlefield"]}
                        found,=[x for x in t.opp["battlefield"] if x["id"] not in ids]
                        assert found["name"]=="Forest" and found["tapped"]
                    elif i==20:
                        assert not targets and (diff,hand)==(1,1)
                    elif i==65:
                        target,=targets
                        assert target["ownerSeat"]==2 and t.opp["life"]==before["life"]+1
                        body,=[x for x in t.opp["battlefield"] if x["id"]==target["id"]]
                        for stat in ("power","toughness"):
                            assert body[stat]==target["card"][stat]+1
                        assert "VIGILANCE" in body["keywords"]
                    elif i==2:
                        assert not targets and hand==-1
                        follow=t.view["stackItems"][0]
                        assert follow["source"]["name"]=="Shivan Dragon" and follow["controllerSeat"]==2
                        assert sum(c["land"] for c in before["battlefield"])<6
                    else:raise ValueError(i)
                    return
            _advance(t)
        raise AssertionError(("AI did not cast a prepared copy",name,back))


def check(name,row,spec=None):
    if spec is not None:
        assert row["name"]==name and row["seq"]==spec["fixture"]
        assert KEYS[name] in row["printings"] and row["faces"][1]==PROFILES[CARDS[name]][1]
    i=CARDS[name]
    pool={name:12,LAND:48}
    if i in SUPPORT:
        count=18 if i in {13,17,27} else 22 if i in {25,39,41} else 12
        pool={name:12,SUPPORT[i]:count,LAND:48-count}
    if i==34:pool={name:12,PET:12,"Raise Dead":12,LAND:24}
    if i==13:pool={name:12,ROCK:12,"Seal of Fire":12,LAND:24}
    with table(pool,1,life=60,opponent={LAND if i==40 else ROCK:60}) as t:
        _play(t,i)
    if i in _AI_LANDS:
        _ai(i)
