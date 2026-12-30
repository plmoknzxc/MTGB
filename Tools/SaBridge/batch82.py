"""Printed attack and blocking restrictions with a closed companion condition."""
import re

RULES={
    ("CARDNAME can't attack alone.",):"Attack",
    ("CARDNAME can't attack or block alone.",):"Pair",
    ("CARDNAME can't block alone.",):"Block",
    ("CARDNAME can't attack unless a creature with greater power also attacks.",
     "CARDNAME can't block unless a creature with greater power also blocks."):"Bigger",
    ("CARDNAME can't attack unless at least two other creatures attack.",
     "CARDNAME can't block unless at least two other creatures block."):"Triple",
    ("CARDNAME can't attack unless a black or green creature also attacks.",):"Color",

}


def profile(script):
    lines=script.strip().splitlines()
    if (len(lines)<6 or not re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+",lines[2])
            or not re.fullmatch(r"ManaCost:(?:[1-8]|[WUBRG])(?: [WUBRG])*",lines[1])
            or not re.fullmatch(r"PT:\d+/\d+",lines[3])
            or any(not l.startswith("K:") for l in lines[4:-1])):
        return
    keys=[l[2:] for l in lines[4:-1]]
    reminder=keys[:1] if keys[0] in {"Flying","Vigilance"} else []
    tag=RULES.get(tuple(keys[len(reminder):]))
    oracle=r"\n".join(k.replace("CARDNAME","This creature" if k.startswith("CARDNAME") else "this creature") for k in keys)
    if tag and lines[-1]=="Oracle:"+oracle:
        return dict(kind="Modular",event="nonland",target="Formation",ops=[[tag,0,0]],
                    keys=keys,cost="",creature=True,lines=lines[1:4],trigger="")
