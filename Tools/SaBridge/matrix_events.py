"""Generate action streams and independent trigger queues from SA clauses."""
from collections import Counter
import re

from component_lab import require, DRIVERS
from matrix_model import token, stats, initial, stable, buff, fixture, KEYS
from quantity_plan import fields

EXTRA = {
    "spell":dict(DRIVERS["creature"],ValidCard="Instant,Sorcery"),
    "artifact":dict(DRIVERS["creature"],ValidCard="Artifact"),
    "land":dict(DRIVERS["enter"],ValidCard="Land.YouCtrl"),
    "anyCreature":dict(DRIVERS["enter"],ValidCard="Creature.YouCtrl"),
}
EVENTS = {
    "land":("Bone Saw","Forest","Memnite"),
    "spell":("Whitesun's Passage","Bone Saw","Whitesun's Passage"),
    "artifact":("Bone Saw","Fugitive Wizard","Memnite"),
    "anyCreature":("Memnite","Bone Saw","Fugitive Wizard"),
    "life":("Whitesun's Passage","Memnite","Whitesun's Passage"),
    "creature":("Memnite","Bone Saw","Fugitive Wizard"),
    "enter":("Memnite","Bone Saw","Fugitive Wizard"),
    "noncreature":("Bone Saw","Memnite","Whitesun's Passage"),
}
FOLLOW = dict(Mode="CounterAddedOnce",ValidCard="Card.Self",CounterType="P1P1",TriggerZones="Battlefield")


def triggers(lines,defs,parse_chain):
    parsed=[]
    for line in lines:
        if not line.startswith("T:"):
            continue
        d=fields(line[2:])
        ref=d.pop("Execute",None)
        d.pop("TriggerDescription",None)
        limit=d.pop("ActivationLimit","")
        first=d.pop("FirstTime","False")
        require(limit in ("","1") and first in ("True","False"),"trigger limit")
        require(ref in defs and defs[ref].startswith("DB$ "),"trigger reference")
        key=next((k for k,v in {**DRIVERS,**EXTRA,"counter":FOLLOW}.items() if d==v),None)
        require(key and (first=="False" or key=="life"),"trigger "+str(d.get("Mode"))+" "+str(d.get("ValidCard",""))+" "+str(d.get("Destination","")))
        ops=parse_chain([defs[ref]],defs,None)
        for op in ops:
            if op["op"]=="Token":
                require(op.get("TokenOwner","You")=="You" and type(op["n"])==int and op["n"]>0,"token driver")
                continue
            require(set(op)<={"op","Defined","n"} and isinstance(op.get("n"),int) and op["n"]>0,"trigger effect")
            require((op["op"]=="PutCounter" and op.get("Defined")=="Self") or
                    (op["op"] in ("Draw","GainLife","LoseLife","DealDamage","Mill") and
                     op.get("Defined","You") in ("You","Player.Opponent")),"trigger subject")
        parsed.append((key,limit=="1" or first=="True",ops))
    return parsed


def stream(name,lines,defs,parse_chain):
    rules=triggers(lines,defs,parse_chain)
    drivers={k for k,_,_ in rules if k in EVENTS}
    require(drivers and len({k for k,_,_ in rules})==len(rules),"simultaneous trigger ordering")
    require(not any(l.startswith(("S:","R:","A:SP$")) or l=="ALTERNATE" for l in lines),"other event modifiers")
    body="Creature" in lines[2].split(":")[1].split()
    require(body or lines[2] in ("Types:Artifact","Types:Enchantment"),"trigger permanent")
    require(not body or re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]),"event base stats")
    keys=[l[2:] for l in lines if l.startswith("K:")]
    require(set(keys)<=KEYS-{"Haste"},"event keywords")
    base=list(map(int,lines[3][3:].split("/"))) if body else [None,None]
    require(not (drivers & {"anyCreature","enter"} and any(
        op["op"]=="Token" for _,_,ops in rules for op in ops)),"token reentry")
    for driver in sorted(drivers):
        s=fixture(name,"4 W W U",0,False,False)
        s.update(events=list(EVENTS[driver]),tap=[])
        for p in s["fixture"]["players"]:
            p["battlefield"]=[]
            p["hand"]=[]
        p=s["fixture"]["players"][0]
        p["battlefield"]=s["mana"].copy()
        state=initial(s)
        p["battlefield"].append(name)
        state[0]["board"][name]=base+[0,False,0,keys.copy()]
        history=[]
        fired=Counter()
        for action in s["events"]:
            height=[]
            pending=[]
            def emit(event):
                for i,(kind,once,effects) in enumerate(rules):
                    if event==kind and (not once or not fired[i]):
                        pending.append(effects)
                        fired[i]+=1
                        require(fired[i]<=12,"trigger cycle")
            def dispatch(*kinds):
                size=len(pending)
                for kind in kinds:
                    emit(kind)
                require(len(pending)-size<=1,"simultaneous cast or entry")
            if action=="Forest":
                state[0]["board"][action]=stats(action)
                emit("land")
            else:
                pending.append(None)
                dispatch("noncreature" if action in ("Bone Saw","Whitesun's Passage") else "creature",
                         "artifact" if action in ("Bone Saw","Memnite") else
                         "spell" if action=="Whitesun's Passage" else "")
            while pending:
                height.extend([len(pending)]*2)
                effect=pending.pop()
                if effect is None:
                    if action=="Whitesun's Passage":
                        state[0]["graveyard"].append(action)
                        state[0]["life"]+=5
                        emit("life")
                    else:
                        state[0]["board"][action]=stats(action)
                        if action!="Bone Saw":
                            dispatch("enter","anyCreature")
                    continue
                for op in effect:
                    i=int(op.get("Defined")=="Player.Opponent")
                    seat=state[i]
                    kind,n=op["op"],op["n"]
                    if kind=="Token":
                        seat["tokens"].extend(token(op,n))
                    elif kind=="PutCounter":
                        require(body,"counter on noncreature")
                        row=seat["board"][name]
                        buff(row,n,n,[])
                        row[4]+=n
                        emit("counter")
                    elif kind in ("Draw","Mill"):
                        seat["library"]-=n
                        seat["hand" if kind=="Draw" else "graveyard"]+=["Forest" if i else "Island"]*n
                    else:
                        seat["life"]+=n if kind=="GainLife" else -n
                        if not i and kind=="GainLife":
                            emit("life")
            history.append(dict(stack=height,state=stable(state)))
        require(fired and all(fired[i] for i in range(len(rules))),"unexercised follow-up")
        yield driver,"trigger sequence",(s,dict(events=history,reject=[]))
