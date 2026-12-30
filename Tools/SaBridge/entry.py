"""Closed entry-counter profiles. Declared counter amounts drive independent assertions."""
import re

def profile(script,cases):
    lines=script.strip().splitlines()
    if len(lines)<6 or not lines[-1].startswith("Oracle:") or not re.fullmatch(r"PT:\d+/\d+",lines[3]):
        return
    if not re.fullmatch(r"Types:(?:Artifact )?Creature [\w -]+",lines[2]):
        return
    if not re.fullmatch(r"ManaCost:(?:[1-9] )?[WUBRG]{1,2}(?: [WUBRG]{1,2})*|ManaCost:[1-9]",lines[1]):
        return
    keys=[k[2:] for k in lines[4:-1] if k.startswith("K:")]
    if len(set(keys))!=len(lines)-5:
        return
    special=[k for k in keys if k not in {"Flash","First Strike","Haste","Lifelink","Flying","Vigilance"}]
    if special==["Modular:4","Riot"]:
        special=["Modular:4"]
    if len(special)!=1 and not (len(keys)==2 and keys[0] in ("Convoke","Improvise")):
        return
    part=special[0]
    oracle=lines[-1][7:]
    trigger=""
    sunburst=part in {"Sunburst","Modular:Sunburst"} and "Artifact Creature " in lines[2] and lines[3]=="PT:0/0" and "Sunburst (" in oracle
    if part=="Sunburst" and sunburst:
        kind,value="Sunburst",1
    elif part in ("Convoke","Improvise") and len(keys)==2 and keys[1] in ("Hexproof","Indestructible","Menace") and oracle.startswith(part+" (") and keys[1] in oracle:
        kind,value=part,0
    elif (re.fullmatch("Modular:[1-4]",part) or sunburst) and "Artifact Creature " in lines[2] and lines[3]=="PT:0/0":
        kind="Transfer"
        value=1 if sunburst else int(part[-1])
        if not sunburst and f"Modular {value} (" not in oracle:
            return
        if "Riot" in keys and "Riot" not in oracle:
            return
        trigger="套件：你可以将此生物死亡时的+1/+1指示物放在目标神器生物上。"
    elif part=="etbCounter:P1P1:3" and "enters with three +1/+1 counters" in oracle:
        kind,value="EntryPlus",3
    elif part=="etbCounter:M1M1:1:no Condition:This creature enters with a -1/-1 counter on it." and "enters with a -1/-1 counter" in oracle:
        kind,value="EntryMinus",-1
    elif re.fullmatch(r"etbCounter:P1P1:1:Adamant\$ (White|Red|Any)(:Adamant — .*)?",part) and oracle.startswith(("Adamant",r"Haste\nAdamant")):
        kind,value="Adamant",1
    elif re.fullmatch(r"Devour:[1-3](:Artifact)?",part) and "Devour " in oracle:
        kind,value="Devour",int(part[7])
        if ("Devour "+("artifact " if part.endswith(":Artifact") else "")+str(value)+" (") not in oracle:
            return
        trigger="吞噬：选择任意数量的"+("神器" if part.endswith(":Artifact") else "生物")+f"牺牲，每牺牲一个便多带{value}个+1/+1指示物进场。"
    else:
        return
    required=["combat","effects","entry"]
    if kind in ("Convoke","Improvise"):
        required.append("tap_payment")
    if "Hexproof" in keys:
        required.append("targeting")
    if " WB" in lines[1]:
        required.append("hybrid")
    return dict(kind="Modular",event="nonland",target=kind,cost="",trigger=trigger,
                creature=True,ops=[[kind,value,0]],lines=lines[1:4],keys=keys,
                auto=[],entryWindow=kind,requires=sorted(cases[k] for k in required))
