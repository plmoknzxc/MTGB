"""Plan checks by event and affected game state. Never admit a reduced script."""
import re
from collections import Counter
from itertools import combinations

# Two effects trying to replace the same event cannot be proved by running
# their isolated tests. Independent consumers can be combined in any order.
EXCLUSIVE = {
    "伤害替代":{"Wither","Infect"},
    "中毒计算":{"Infect","Toxic"},
    "死亡后回场":{"Persist","Undying"},
    "死亡触发排序":{"Persist","Undying","Soulshift","Afterlife"},
    "阻挡时身材":{"Bushido","Rampage","Flanking"},
    "进场选择":{"Riot","Unleash","Fabricate","Bloodthirst"},
}
OVERLAPS = {
    frozenset(("Wither","Persist")):"wither-persist",
    frozenset(("Defender","Wither")):"defending-damage",
    frozenset(("Defender","Infect")):"defending-damage",
    frozenset(("Soulshift","Soulshift")):"repeat-recovery",
    frozenset(("Extort","Soulshift")):"cast-and-die",
    frozenset(("Extort","Afterlife")):"cast-and-die",
    frozenset(("Prowess","Hexproof")):"target-then-pump",
    frozenset(("Prowess","Shroud")):"reject-self-target",
    frozenset(("Prowess","Prowess")):"repeat-pump",
}


def interactions(keys):
    kinds=[key.split(":")[0] for key in keys]
    for event,group in EXCLUSIVE.items():
        if len(group.intersection(kinds))>1:
            return [],event+"需联合验证"
    if "Defender" in kinds and set(kinds)&{"Toxic","Renown","Rampage","Bushido","Flanking"}:
        return [],"需要替代进攻场景"
    return sorted({OVERLAPS[pair] for pair in map(frozenset,combinations(kinds,2))
                   if pair in OVERLAPS}),""


def split_triggers(lines, recognize):
    # Consume each full printed clause once. Order in the Oracle and order in
    # the SA script need not match. Every reduced part is recognition-only.
    if len(lines)<7 or not lines[-1].startswith("Oracle:"):
        return None
    clauses=lines[-1][7:].split(r"\n")
    keys=lines[4:-1]
    soul=[k for k in keys if k.startswith("K:Soulshift:")]
    if len(soul)==2 and soul[0]==soul[1] and re.fullmatch("K:Soulshift:[3-8]",soul[0]):
        n=soul[0][-1]
        pair=f"Soulshift {n}, soulshift {n} (When this creature dies, you may return up to two target Spirit cards with mana value {n} or less from your graveyard to your hand.)"
        if pair not in clauses:
            return None
        clauses[clauses.index(pair)]=f"Soulshift {n} (When this creature dies, you may return target Spirit card with mana value {n} or less from your graveyard to your hand.)"
        keys.remove(soul[0])
        spec,_=recognize("\n".join(lines[:4]+keys+["Oracle:"+r"\n".join(clauses)]))
        if spec and spec["target"]=="Soulshift":
            spec["keys"]=[k[2:] for k in lines[4:-1]]
            spec["ops"].append(spec["ops"][0].copy())
            return spec
    if keys.count("K:Extort")!=1:
        return None
    for i,clause in enumerate(clauses):
        if not clause.startswith("Extort "):
            continue
        cast,_=recognize("\n".join(lines[:4]+["K:Extort","Oracle:"+clause]))
        rest,_=recognize("\n".join(lines[:4]+[k for k in keys if k!="K:Extort"]+
                                  ["Oracle:"+r"\n".join(clauses[:i]+clauses[i+1:])]))
        if not cast or not rest or rest["target"] not in ("Afterlife","Soulshift"):
            return None
        rest["keys"]=[k[2:] for k in lines[4:-1]]
        rest["ops"].extend(cast["ops"])
        rest["requires"]=sorted(set(rest["requires"]+cast["requires"]))
        rest["extraChecks"]=[cast]
        return rest


def plan(script, recognize, cases):
    lines=script.strip().splitlines()
    keys=[l[2:] for l in lines[4:-1] if l.startswith("K:")]
    checks,reason=interactions(keys)
    if reason:
        return None,reason
    spec,why=recognize(script)
    if not spec:
        spec=split_triggers(lines,recognize)
    if not spec:
        return None,why
    if Counter(spec["keys"])!=Counter(keys):
        return None,"未覆盖所有异能实例"
    if cases["prowess"] in spec["requires"] and (spec["target"]!="Abilities" or spec["auto"]):
        return None,"灵技与其它触发需验证顺序"
    if checks:
        spec["interactions"]=checks
    return spec,""


def evidence(spec):
    return {k:spec[k] for k in ("keys","auto","target","requires","ops","interactions","extraChecks","triggerTexts","prowessCount","phyrexian","blockRequirement","combatTrigger","graveAbility","lifecycle") if k in spec}
