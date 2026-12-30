"""Independent state model and witness selection for SA regression diagnostics.

Selectors are enforced closed-world on the fixture catalog. No engine outputs,
card titles or localized reminder text are used to derive expected results.
"""
from copy import deepcopy
import re

from component_lab import KEYS, require

# name -> types and colors, power, toughness, printed keywords
WALKER="Jace, Memory Adept"
UNITS = {
    WALKER: ("Planeswalker Blue Jace",None,None,()),
    "Runeclaw Bear": ("Creature Bear Green",2,2,()),
    "Gigantosaurus": ("Creature Dinosaur Green",10,10,()),
    "Storm Crow": ("Creature Bird Blue",1,2,("Flying",)),
    "Vampire Noble": ("Creature Vampire Noble Black",3,2,()),
    "Scion of Ugin": ("Creature Dragon Spirit Colorless",4,4,("Flying",)),
    "Fugitive Wizard": ("Creature Human Wizard Blue",1,1,()),
    "Ornithopter": ("Artifact Creature Thopter Colorless",0,2,("Flying",)),
    "Memnite": ("Artifact Creature Construct Colorless",1,1,()),
    "Bone Saw": ("Artifact Equipment Colorless",None,None,()),
    "Fervor": ("Enchantment Red",None,None,()),
    "Forest": ("Basic Land Forest Colorless",None,None,()),
    "Holy Day": ("Instant White",None,None,()),
}
BOARD = ("Runeclaw Bear","Gigantosaurus","Storm Crow","Vampire Noble","Scion of Ugin","Ornithopter","Bone Saw","Fervor")
YARD = ("Fugitive Wizard","Holy Day","Bone Saw","Storm Crow")
MANA = dict(W="Plains", U="Island", B="Swamp", R="Mountain", G="Forest")
PLAYERS = [(i,"player","") for i in range(2)]
ZONES = ("battlefield","graveyard","hand","exile")


def matches(arm, obj):
    i,zone,name = obj
    if zone=="player":
        return arm in ("Player","Any") or (arm in ("Opponent","Player.Opponent") and i==1)
    labels,power,toughness,keys = UNITS[name]
    tags=set(labels.split())|{"Card"}
    if not (tags & {"Instant","Sorcery"}):
        tags.add("Permanent")
    parts=re.split(r"[.+]",arm)
    if parts[0]=="Any":
        require(len(parts)==1,"unsupported Any qualifier")
        return bool(tags & {"Creature","Planeswalker"})
    if parts[0] not in tags:
        return False
    good=True
    for word in parts[1:]:
        if word in ("YouCtrl","YouOwn","OppCtrl","OppOwn"):
            good &= (i==int(word.startswith("Opp")))
        elif word in ("tapped","untapped"):
            # The second grounded creature on each side is pre-tapped.
            good &= ((name=="Gigantosaurus") == (word=="tapped"))
        elif word in ("withFlying","withoutFlying"):
            good &= (("Flying" in keys)==(word=="withFlying"))
        elif m:=re.fullmatch(r"(power|toughness)(LE|GE|LT|GT|EQ)(\d+)",word):
            n=power if m[1]=="power" else toughness
            limit=int(m[3])
            good &= {"LE":n<=limit,"GE":n>=limit,"LT":n<limit,"GT":n>limit,"EQ":n==limit}[m[2]]
        elif word in ("Artifact","Creature","nonArtifact","nonBlack","nonLand","nonGreen","nonWhite",
                      "nonBlue","nonRed","Red","Green","Blue","White","Black","Enchantment","Permanent"):
            good &= (word.removeprefix("non") in tags) != word.startswith("non")
        else:
            raise ValueError("selector "+word)
    return good


def has_walker(d):
    return "Planeswalker" in d.get("ValidTgts","") or "Any" in d.get("ValidTgts","").split(",")


def targets(d, *, trigger=False):
    """Cover each arm and controller, lower/upper counts, and near misses."""
    zone=d.get("TgtZone",d.get("Origin","Battlefield")).lower()
    require(zone in ("battlefield","graveyard"),"target zone "+zone)
    options=[(i,zone,n) for i in (0,1) for n in (BOARD if zone=="battlefield" else YARD)]
    if zone=="battlefield":
        if has_walker(d):
            options.extend((i,zone,WALKER) for i in (0,1))
        options += PLAYERS
    eligible=[]
    witnesses=[]
    for arm in d["ValidTgts"].split(","):
        matches_arm=[o for o in options if matches(arm,o)]
        require(matches_arm,"no witness "+arm)
        for i in (0,1):
            for typ in ("player",zone):
                side=[o for o in matches_arm if o[0]==i and o[1]==typ]
                if side:
                    witnesses.append(side[0])
                    if arm=="Any" and (i,zone,WALKER) in side:
                        witnesses.append((i,zone,WALKER))
        eligible.extend(matches_arm)
    eligible=list(dict.fromkeys(eligible))
    lo,hi=(int(d.get(k,"1")) for k in ("TargetMin","TargetMax"))
    require(0<=lo<=hi<=5 and hi>0 and hi<=len(eligible),"target count")
    picks=[]
    for count in sorted({lo,1 if lo==0 else lo,hi}):
        if count==0:
            picks.append(())
        else:
            for w in dict.fromkeys(witnesses):
                rest=[o for o in eligible if o!=w]
                rest.sort(key=lambda o:o[0]==w[0])
                picks.append(tuple([w]+rest[:count-1]))
    if trigger and len(eligible)==1 and lo==hi==1:
        return picks,[]
    invalid=[]
    if lo:
        invalid.append(tuple(eligible[:lo-1]))
    if hi>1:
        invalid.append((eligible[0],)*hi)
    if hi<len(eligible):
        invalid.append(tuple(eligible[:hi+1]))
    # Wrong controller, type, zone and player must not be accepted.
    for pool in (options, PLAYERS, [(0,"graveyard","Fugitive Wizard")] if zone=="battlefield" else [(0,"battlefield","Runeclaw Bear")]):
        wrong=next((o for o in pool if o not in eligible),None)
        if wrong:
            invalid.append(tuple([wrong]+eligible[:max(0,lo-1)]))
    return list(dict.fromkeys(picks)),list(dict.fromkeys(invalid))


def fixture(name,cost,x,grave,late):
    lands=[]
    for symbol in cost.split():
        if symbol=="X" or symbol.isdigit():
            lands.extend(["Plains"]*(x if symbol=="X" else int(symbol)))
        else:
            lands.append(MANA[symbol])
    players=[]
    for i in range(2):
        players.append(dict(life=50,hand=[name] if not i else [],library=["Forest" if i else "Island"]*40,
                            graveyard=list(YARD) if grave else [],battlefield=list(BOARD)+(lands if not i else [])))
    return dict(fixture=dict(name="automation",players=players,start=dict(turn=5,active=0,phase="main1")),
                mana=lands,keywords=sorted(KEYS-{"Haste"}),tap=[(i,"battlefield","Gigantosaurus") for i in (0,1)],
                targets=[],reject=[],modes=[],x=x,late=late,expiry=False)


def stats(name):
    _,p,t,keys=UNITS[name]
    return [p,t,0,False,0,list(keys)]+([4] if name==WALKER else [])


def initial(s):
    state=[]
    for i,p in enumerate(s["fixture"]["players"]):
        board={n:stats(n) for n in p["battlefield"] if n not in s["mana"]}
        for seat,_,n in s["tap"]:
            if i==seat:
                board[n][3]=True
        state.append(dict(tokens=[],board=board,life=p["life"],hand=p["hand"][1:] if not i else [],
                          library=len(p["library"]),graveyard=p["graveyard"].copy(),exile=[]))
    state[0]["life"]-=s.get("payLife",0)
    if "price" in s:
        _,zone,name=s["price"]
        if zone=="hand":
            state[0]["hand"].remove(name)
        else:
            del state[0]["board"][name]
        state[0]["graveyard"].append(name)
    return state


def stable(state):
    view=deepcopy(state)
    for p in view:
        for zone in ("hand","exile","graveyard"):
            p[zone].sort()
        p["tokens"].sort(key=str)
        for row in p["board"].values():
            row[5]=sorted(set(row[5]))
    return view


def buff(row,p,t,keys):
    require(row[0] is not None,"not a creature")
    row[0]+=p
    row[1]+=t
    row[5].extend(keys)


def check_dead(state):
    for p in state:
        for name,row in list(p["board"].items()):
            if (name==WALKER and row[6]<=0) or (row[1] is not None and row[1]<=row[2]):
                p["graveyard"].append(name)
                del p["board"][name]


def compute(state,s,group,expr):
    """Evaluate where the node is reached, after costs and preceding nodes."""
    body,_,op=expr.partition("/")
    kind,_,key=body.partition("$")
    if kind in ("Targeted","ParentTargeted","Sacrificed") and key in ("CardPower","CardToughness"):
        if kind=="Sacrificed":
            name=s["price"][2]
            n=stats(name)[int(key=="CardToughness")]
        else:
            require(len(group)==1,"quantity target count")
            i,zone,name=group[0]
            require(zone=="graveyard" or (zone=="battlefield" and name in state[i]["board"]),"quantity source left play")
            row=stats(name) if zone=="graveyard" else state[i]["board"][name]
            n=row[int(key=="CardToughness")]
        require(n is not None,"not a creature")
    elif body=="Count$CardsInYourHand":
        n=len(state[0]["hand"])
    elif body=="Count$Valid Land.YouCtrl":
        n=len(s["mana"])
    elif body=="Count$Domain":
        n=len(set(s["mana"]))
    elif body=="Count$ValidGraveyard Card.YouOwn":
        n=len(state[0]["graveyard"])
    elif body.startswith("Count$ValidGraveyard ") or body.startswith("Count$Valid "):
        zone="graveyard" if "ValidGraveyard" in body else "battlefield"
        arms=body.partition(" ")[2].split(",")
        require(all(a.split(".")[0] in ("Creature","Artifact","Enchantment","Instant","Permanent") for a in arms),
                "count selector")
        require(all(not p["tokens"] for p in state),"token counting")
        n=sum(any(matches(a,(i,zone,name)) for a in arms) for i,p in enumerate(state)
              for name in (p["graveyard"] if zone=="graveyard" else p["board"]) if name in UNITS)
    else:
        raise ValueError("computed X "+body)
    require(op in ("","Times.2","Times.3","Plus.1","Plus.2"),"quantity modifier")
    return {"":n,"Times.2":2*n,"Times.3":3*n,"Plus.1":n+1,"Plus.2":n+2}[op]


def token(d,count):
    from scenarios171 import TOKEN_TEMPLATES
    key=d["TokenScript"]
    require(key in TOKEN_TEMPLATES and 0<=count<=12,"unverified token "+key)
    p=t=None
    kws=[]
    if key!="c_a_treasure_sac":
        m=re.fullmatch(r"[wubrgc]+_([1-9])_([1-9])_(?:a_)?[a-z]+(?:_warrior|_soldier|_monk)?(?:_(flying|vigilance))?",key)
        require(m,"unknown token traits "+key)
        p,t=int(m[1]),int(m[2])
        if m[3]:
            kws.append(m[3].capitalize())
    # The existing wire adapter maps this raw engine name to Elemental Token.
    title="Blue and Red Elemental Token" if key=="ur_1_1_elemental" else TOKEN_TEMPLATES[key][1]
    return [[title,p,t,d.get("TokenTapped")=="True",kws.copy()] for _ in range(count)]


def resolve(s,steps,source):
    state=initial(s)
    if "body" in s:
        state[0]["board"][source]=deepcopy(s["body"])
    slot=0
    previous=None
    temporary=False
    for d in steps:
        op=d["op"]
        parent=previous
        if "ValidTgts" in d:
            group=s["targets"][slot]
            slot+=1
            previous=group
        elif op=="PumpAll":
            require(not any(p["tokens"] for p in state),"group includes token")
            group=[(i,"battlefield",n) for i,p in enumerate(state) for n in p["board"]
                   if matches(d["ValidCards"],(i,"battlefield",n))]
        else:
            defined=d.get("Defined",d.get("TokenOwner","You"))
            if defined in ("You","Player.Opponent"):
                group=[PLAYERS[int(defined!="You")]]
            elif defined=="Self" and "body" in s:
                group=[(0,"battlefield",source)]
            elif defined in ("Targeted","TargetedController"):
                require(previous is not None and len(previous)==1,"dependent target")
                group=previous if defined=="Targeted" else [PLAYERS[previous[0][0]]]
            else:
                raise ValueError("defined "+defined)
        if any(str(d.get(k,"")).endswith("X") for k in ("n","p","t")):
            quantity_group=parent if s["expr"].startswith("ParentTargeted$") else previous or group
            require(quantity_group,"no quantity parent")
            value=compute(state,s,quantity_group,s["expr"])
            d={k:(value*(-1 if str(v).startswith("-") else 1)
                  if k in ("n","p","t") and str(v).endswith("X") else v) for k,v in d.items()}
        for i,zone,n in group:
            p=state[i]
            v=d.get("n",0)
            if op=="Token":
                require(zone=="player","token seat")
                p["tokens"].extend(token(d,v))
            elif op in ("Destroy","ChangeZone"):
                dest=d.get("Destination","Graveyard").lower()
                require(zone==d.get("Origin","Battlefield").lower() and dest in ZONES and zone!=dest,"zone")
                if zone=="battlefield":
                    del p["board"][n]
                else:
                    p[zone].remove(n)
                if dest=="battlefield":
                    require(n not in state[0]["board"] and "Creature" in UNITS[n][0],"reanimation object")
                    seat=0 if d.get("GainControl")=="True" else i
                    state[seat]["board"][n]=stats(n)
                    if seat!=i:
                        state[seat]["board"][n].append(i)
                    state[seat]["board"][n][3]=d.get("Tapped")=="True"
                else:
                    p[dest].append(n)
            elif zone=="player":
                if op in ("Draw","Mill"):
                    p["library"]-=v
                    p["hand" if op=="Draw" else "graveyard"]+=["Forest" if i else "Island"]*v
                else:
                    require(op in ("DealDamage","LoseLife","GainLife"),"player effect "+op)
                    p["life"]+=v if op=="GainLife" else -v
            else:
                require(zone=="battlefield" and n in p["board"],"absent recipient")
                row=p["board"][n]
                if op=="DealDamage":
                    if n==WALKER:
                        row[6]-=v
                    else:
                        row[2]+=v
                elif op in ("Tap","Untap"):
                    row[3]=op=="Tap"
                elif op in ("Pump","PumpAll"):
                    buff(row,d["p"],d["t"],d["keys"])
                    temporary=True
                elif op=="PutCounter":
                    buff(row,v,v,[])
                    row[4]+=v
                else:
                    raise ValueError("object effect "+op)
    check_dead(state)
    if "body" not in s:
        state[0]["graveyard"].append(source)
    result={"resolved":stable(state),"stack":[1,1]*(1+int("body" in s)),"reject":[True]*(len(s["reject"])+bool(s["mana"])+2*("price" in s)+int("payLife" in s))}
    if s["late"]:
        state[0]["board"]["Memnite"]=stats("Memnite")
        result["late"]=stable(state)
    if temporary:
        s["expiry"]=True
        for p in state:
            require(len(p["hand"])<=7,"discard at cleanup")
            for n,row in p["board"].items():
                base=s["body"] if n==source else stats(n)
                if base[0] is not None:
                    row[:3]=[base[0]+row[4],base[1]+row[4],0]
                row[5]=base[5]
        for token_row in state[1]["tokens"]:
            token_row[3]=False
        for row in state[1]["board"].values():
            row[3]=False
        state[1]["library"]-=1
        state[1]["hand"].append("Forest")
        result["end"]=stable(state)
    return result
