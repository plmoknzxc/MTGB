"""Additional nonland permanents with an independent cast and effect fixture."""
import re

BASIC = {"Flying", "Trample", "Menace", "Vigilance", "First Strike", "Haste",
         "Indestructible", "Lifelink", "Deathtouch", "Reach", "Double Strike"}
MANA = re.compile(r"A:AB\$ Mana \| Cost\$ (.+?) \| Produced\$ (Any|[WUBRGC](?: [WUBRGC])*)(?: \| Amount\$ ([1-5]))? \| SpellDescription\$ (Add .+\.)")
PRICE = re.compile(r"(?:(?:[1-3] )?(?:[WUBRG] )?)?(?:T )?(?:PayLife<[12]> |Sac<1/CARDNAME> )?")


def profile(script):
    lines = script.strip().splitlines()
    if len(lines)<5 or not re.fullmatch(r"ManaCost:(?:[0-9]+|[WUBRG])(?: [WUBRG])*", lines[1]):
        return
    creature = "Creature" in lines[2].split(":")[-1].split()
    if not creature and lines[2] not in ("Types:Artifact", "Types:Enchantment"):
        return
    start = 4 if creature else 3
    if creature and not re.fullmatch(r"PT:\d+/\d+", lines[3]):
        return
    if not lines[-1].startswith("Oracle:"):
        return
    rows = lines[start:-1]
    keys = [k[2:] for k in rows if k.startswith("K:")]
    extra = [k for k in keys if k not in BASIC]
    oracle = re.sub(r" \([^()]*\)", "", lines[-1][7:])
    abilities = [k for k in rows if not k.startswith("K:")]
    cost = ""
    if not abilities and creature:
        skill = [k for k in extra if not re.fullmatch(
            r"Defender|Shroud|Fear|Landwalk:(?:Island|Forest|Mountain)|Protection from (?:white|green)",k)]
        if len(skill)==1 and re.fullmatch(r"(?:Echo|Cumulative upkeep):(?:[1-9] )?[WUBRG](?: [WUBRG])*",skill[0]):
            tag, cost = skill[0].split(":")
            printed = "".join("{"+c+"}" for c in cost.split())
            if tag+" "+printed not in oracle:
                return
            target = "Echo" if tag=="Echo" else "Cumulative"
            trigger = ("回响"+printed+"。若不支付，牺牲此永久物。" if target=="Echo" else
                       "累积维持"+printed+"。放置一个岁月指示物，每有一个便须支付一次费用，否则牺牲此永久物。")
            return dict(kind="Modular",event="nonland",target=target,ops=[[target,0,0]],keys=sorted(keys),
                        trigger=trigger,lines=lines[1:start],creature=True,cost=cost)
        walks=[k[9:] for k in extra if k.startswith("Landwalk:")]
        if len(walks)==1 and (not skill or skill==["Landwalk:"+walks[0]]) and walks[0] in {
                "Forest","Mountain","Land.Legendary","Land.nonBasic","Land.untapped","Swamp.Snow","Forest.Snow"}:
            return dict(kind="Modular",event="nonland",target="Landwalk",ops=[[walks[0],0,0]],keys=sorted(keys),
                        trigger="",lines=lines[1:start],creature=True,cost="")
        if skill and (skill[0].startswith("Bloodthirst:") or skill[0].startswith("Protection:")):
            extra=skill
    if len(abilities)==1 and not extra:
        m=MANA.fullmatch(abilities[0])
        if not m:
            return
        cost, output, amount, printed=m.groups()
        if not PRICE.fullmatch(cost+" ") or not oracle.endswith(": "+printed):
            return
        n = int(amount or 1)
        if output=="Any":
            if printed != {1:"Add one mana of any color.",2:"Add two mana of any one color.",
                           3:"Add three mana of any one color."}.get(n):
                return
        elif printed!="Add "+"".join("{"+c+"}" for c in output.split())*n+".":
            return
        life = re.search(r"PayLife<(\d+)>",cost)
        ops=[[output.replace(" ",""),n,int(life[1]) if life else 0]]
        target="Mana"
    elif not abilities and creature and len(extra)==1 and re.fullmatch(r"Bloodthirst:[1-9]|Unleash|Riot",extra[0]):
        target,_,n=extra[0].partition(":")
        if extra[0].replace(":"," ") not in oracle:
            return
        ops=[[target,int(n or 1),0]]
    elif not abilities and creature and extra==["Skulk"] and "skulk" in oracle.lower():
        target="Skulk"
        ops=[[target,0,0]]
    elif not abilities and creature and extra and all(k.startswith("Protection:") for k in extra):
        target="Protection"
        ops=[]
        for k in extra:
            kind=k.split(":")[1].split(".")[-1]
            if kind not in {"Artifact","Creature","Enchantment","Land","Vampire","Werewolf","Zombie",
                            "Demon","Dragon","Kavu","Goblin"} or "from "+kind.lower() not in oracle.lower():
                return
            ops.append([kind,0,0])
    elif not creature and keys==["Indestructible"] and not abilities and oracle=="Indestructible":
        target="Indestructible"
        ops=[[target,0,0]]
    else:
        return
    return dict(kind="Modular", event="nonland", target=target, ops=ops, keys=sorted(keys),
                trigger={"Unleash":"令此生物带着一个+1/+1指示物进场（有此指示物时它不能阻挡）",
                         "Riot":"选择+1/+1指示物或敏捷"}.get(target,""),
                lines=lines[1:start],creature=creature,cost=cost)
