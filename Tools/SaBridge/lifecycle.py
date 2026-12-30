"""One lifecycle action plus independent evasion/combat keywords."""
import re
from collections import Counter
from batch76 import BASIC

TEXT = {
    "Mentor":"训导：在目标力量较小的攻击生物上放置一个+1/+1指示物。",
    "Myriad":"繁影：为防御牌手以外的每位对手派出攻击该对手的复制品。",
    "Outlast":"延生：在此生物上放置一个+1/+1指示物。",
    "Dash":"掩袭：将此生物移回其拥有者手上。",
    "Fading":"消退：移去一个消退指示物。若无法移去，牺牲此生物。",
    "Vanishing":"消逝：移去一个计时指示物。",
    "Ingest":"摄食：受伤害的牌手放逐其牌库顶牌。",
    "Devoid":"",
    "Ward":"守护：除非该咒语或异能的操控者支付费用，否则反击之。",
    "Banding":"",
    "Phasing":"",
}
COST = re.compile(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*")

def suspend(lines, keys, cases):
    if not re.fullmatch("Types:Creature [\\w -]+", lines[2]):
        return
    other = {"Flying","First Strike","Fear","Shadow","Flanking","Trample",
             "Protection:Card.Black:Protection from black"}
    candidate = [k for k in keys if k not in other]
    if len(candidate)!=1:
        return
    m=re.fullmatch(r"Suspend:([2-5]):((?:1 )?[WUBRG])",candidate[0])
    if not m:
        return
    n,cost=m.groups()
    printed="Suspend "+n+"—"+"".join("{"+x+"}" for x in cost.split())
    oracle=re.sub(r" \([^()]*\)","",lines[-1][7:]).lower()
    expected=[printed if k==candidate[0] else k.split(":")[-1] for k in keys]
    if Counter(re.split(r"[,;] |\\n",oracle))!=Counter(k.lower() for k in expected):
        return
    needed=["combat","effects","lifecycle"]
    if "Fear" in keys:
        needed.append("fear")
    if any(k.startswith("Protection:") for k in keys):
        needed.append("colour")
    return dict(kind="Modular",event="nonland",target="Suspend",cost=cost,
                trigger="延缓：移去一个计时指示物。",creature=True,ops=[["Suspend",int(n),0]],
                lines=lines[1:4],keys=keys,auto=[],lifecycle="Suspend",requires=sorted(cases[k] for k in needed))

def landcycle(lines, keys, cases):
    regular={"Haste","Fear","Reach","Defender","Trample","Vigilance"}
    actions=[]
    printed=[]
    ward=""
    for key in keys:
        m=re.fullmatch(r"TypeCycling:(Island|Swamp|Forest|Mountain|Plains|Basic):(2|1 G)(?::(.*))?",key)
        if m:
            typ,cost,desc=m.groups()
            tag=("Basic land" if typ=="Basic" else typ)+"cycling "+"".join("{"+s+"}" for s in cost.split())
            if desc is not None and desc!=tag:
                return
            actions.append([typ,cost])
            printed.append(tag)
        elif key in regular:
            printed.append(key)
        elif key in ("Ward:2","Ward:3") and not ward:
            ward=key[-1]
            printed.append("Ward {"+ward+"}")
        else:
            return
    if not (1<=len(actions)<=2) or len(actions)==2 and (ward or any(t=="Basic" or c!="2" for t,c in actions)):
        return
    oracle=re.sub(r" \([^()]*\)","",lines[-1][7:]).lower()
    if Counter(re.split(r"[,;] |\\n",oracle))!=Counter(k.lower() for k in printed):
        return
    needed=["combat","effects"]
    if "Fear" in keys:
        needed.append("fear")
    if ward:
        needed.append("lifecycle")
    kind="Ward" if ward else "Landcycle"
    trigger="守护：除非该咒语或异能的操控者支付{"+ward+"}，否则反击之。" if ward else ""
    return dict(kind="Modular",event="nonland",target=kind,cost=ward,trigger=trigger,
                creature=True,ops=[],lines=lines[1:4],keys=keys,auto=[],lifecycle=kind,
                landcycle=actions,requires=sorted([cases[k] for k in needed]+["catalog_cycling::pay_discard_respond_draw_or_search"]))

def zone_change(lines, keys, cases):
    # These copies retain all printed abilities, including hand/graveyard ones.
    if not lines[2].startswith("Types:Creature "):
        return
    printed=[]
    kind=None
    cycle=[]
    for key in keys:
        match=re.fullmatch(r"(Embalm|Eternalize|Madness):((?:[1-6] )?[WUBRG](?: [WUBRG])?)",key)
        if match and not kind:
            kind,cost=match.groups()
            mana="".join("{"+m+"}" for m in cost.split())
            printed.append(kind+" "+mana)
        elif key in {"Flying","Haste","Trample","Double Strike","Lifelink","Vigilance"}:
            printed.append(key)
        elif key=="Cycling:2" and not cycle:
            cycle=[["Draw","2"]]
            printed.append("Cycling {2}")
        elif key=="TypeCycling:Plains:2:Plainscycling {2}" and not cycle:
            cycle=[["Plains","2"]]
            printed.append("Plainscycling {2}")
        else:
            return
    if not kind or kind=="Madness" and cycle:
        return
    oracle=re.sub(r" \([^()]*\)","",lines[-1][7:]).lower()
    if Counter(re.split(r"[,;] |\\n",oracle))!=Counter(k.lower() for k in printed):
        return
    triggers={"Embalm":"遗存：派出此牌的复制品，它额外具有灵俑类别，且为白色，没有法术力费用。",
              "Eternalize":"永生：派出此牌的复制品，它额外具有灵俑类别，且为黑色 4/4，没有法术力费用。",
              "Madness":"疯魔：你可以支付"+mana+"从放逐区施放此牌，否则将其置入坟墓场。"}
    needed=[cases[k] for k in ("combat","effects","lifecycle")]
    if cycle:
        needed.append("catalog_cycling::pay_discard_respond_draw_or_search")
    return dict(kind="Modular",event="nonland",target=kind,cost=cost,trigger=triggers[kind],
                creature=True,ops=[],lines=lines[1:4],keys=keys,auto=[],lifecycle=kind,
                handCycle=cycle,requires=sorted(needed))

def profile(script, cases):
    lines = script.strip().splitlines()
    if len(lines)<6 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:"):
        return
    if not re.fullmatch(r"ManaCost:(?:[1-9] )?[WUBRG]{1,2}(?: [WUBRG]{1,2})*|ManaCost:[1-9]", lines[1]):
        return
    if not re.fullmatch(r"Types:(?:Artifact )?Creature [\w -]+", lines[2]):
        return
    devoid = lines[3]=="Colors:colorless"
    pt = 3+int(devoid)
    if not re.fullmatch(r"PT:\d+/[1-9]\d*",lines[pt]) or any(not l.startswith("K:") for l in lines[pt+1:-1]):
        return
    keys = [l[2:] for l in lines[pt+1:-1]]
    if len(keys)!=len(set(keys)) or devoid!=("Devoid" in keys):
        return
    if any(k.startswith("Suspend:") for k in keys):
        return suspend(lines,keys,cases)
    if not devoid and any(k.startswith(("Embalm:","Eternalize:","Madness:")) for k in keys):
        return zone_change(lines,keys,cases)
    if any(k.startswith("TypeCycling:") for k in keys) and not devoid:
        return landcycle(lines,keys,cases)
    special = [k for k in keys if k not in BASIC|{"Shroud","Defender","Protection from red","Landwalk:Island"}]
    if special==["Devoid","Ingest"]:
        special=["Ingest"]
    if len(special)!=1:
        return
    key=special[0]
    kind,_,cost=key.partition(":")
    if kind not in TEXT:
        return
    if (("Landwalk:Island" in keys and kind!="Phasing")
        or (set(keys)&{"Defender","Protection from red"} and kind!="Banding")
        or ("Shroud" in keys and kind not in {"Vanishing","Fading"})):
        return
    printed=key
    trigger=TEXT[kind]
    if kind in ("Ward","Dash","Outlast"):
        if kind=="Ward" and re.fullmatch(r"PayLife<[1-9]>",cost):
            printed="Ward—Pay "+cost[-2]+" life."
        elif COST.fullmatch(cost):
            printed=kind+" "+"".join("{"+s+"}" for s in cost.split())
        else:
            return
        if kind=="Ward":
            trigger="守护：除非该咒语或异能的操控者支付"+(" "+cost[-2]+" 点生命" if cost.startswith("Pay") else printed[5:])+"，否则反击之。"
    elif kind in ("Fading","Vanishing") and re.fullmatch("[1-9]",cost):
        printed=kind+" "+cost
    elif key!=kind:
        return
    expected=[printed if k==key else "Islandwalk" if k=="Landwalk:Island" else k for k in keys]
    oracle=re.sub(r" \([^()]*\)","",lines[-1][7:]).lower()
    if Counter(re.split(r"[,;] |\\n",oracle))!=Counter(k.lower() for k in expected):
        return
    required=["combat","effects","lifecycle"]
    if "Shroud" in keys:
        required.append("targeting")
    if any(len(s)==2 for s in lines[1][9:].split()):
        required.append("hybrid")
    needed=[cases[k] for k in required]
    if "Landwalk:Island" in keys:
        needed.append("catalog_evasion::landwalk_uses_defending_players_subtypes")
    return dict(kind="Modular",event="nonland",target=kind,cost=cost,trigger=trigger,
                creature=True,ops=[],lines=[lines[1],lines[2],lines[pt]],keys=keys,
                auto=[],lifecycle=kind,requires=sorted(needed))
