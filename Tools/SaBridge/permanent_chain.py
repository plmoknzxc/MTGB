"""Fixed tap sources and continuous creature effects checked against printed subjects."""
import re
from modular import KEYS, localized, fields

TRIBES=set("Ally Angel Cat Centaur Dinosaur Elemental Elf Giant Goblin Griffin Human Illusion Knight Kobold Kor Merfolk Minotaur Phyrexian Sliver Soldier Spirit Squirrel Thopter Turtle Vampire Wall Warlock Warrior Zombie".split())
PLURALS={"Elf":"elves","Merfolk":"merfolk","Ally":"allies","Kor":"kor"}


def clean(text):
    return " ".join(re.sub(r" \([^()]*\)","",text).lower().split())


def continuous(line,printed):
    args=fields(line[2:])
    if args.pop("Mode",None)!="Continuous" or args.pop("Description","")!=printed:
        return
    parts=args.pop("Affected","").replace(".","+").split("+")
    if not parts or len(parts)!=len(set(parts)):
        return
    flags=set(parts)
    own="YouCtrl" in flags
    other="Other" in flags
    flags-={"YouCtrl","Other","Creature"}
    if len(flags)>1 or flags-TRIBES or not flags and "Creature" not in parts:
        return
    tribe=next(iter(flags),"")
    scope=("own" if own else "all")+("_other" if other else "")
    subject=["creatures"] if not tribe else [tribe.lower()+" creatures",PLURALS.get(tribe,tribe.lower()+"s")]
    subjects=[a+s+(" you control" if own else "") for s in subject
              for a in (["other "] if other else ([""] if own else ["","all "]))]
    ops,verbs=[],[]
    mods=[args.pop(key,"0") for key in ("AddPower","AddToughness")]
    if not all(re.fullmatch(r"\+?\d",v) for v in mods):
        return
    x,y=map(int,mods)
    if x or y:
        ops.append(["Boost",x,y])
        verbs.append(f"get {x:+}/{y:+}")
    keys=args.pop("AddKeyword","").split(" & ") if "AddKeyword" in args else []
    if len(set(keys))!=len(keys) or set(keys)-KEYS or len(keys)>2:
        return
    if keys:
        ops.extend([k,0,0] for k in keys)
        verbs.append("have "+" and ".join(keys).lower())
    if args or not ops or clean(printed).split(" — ")[-1] not in [s+" "+" and ".join(verbs)+"." for s in subjects]:
        return
    return "continuous",scope+":"+tribe,ops


def profile(script):
    lines=script.strip().splitlines()
    if len(lines)<5 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:"):
        return
    if not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*",lines[1]):
        return
    creature=bool(re.fullmatch(r"Types:(?:Legendary )?(?:Artifact |Enchantment )?Creature [\w -]+",lines[2]))
    if creature:
        if not re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]):
            return
    elif lines[2] not in ("Types:Artifact","Types:Enchantment","Types:Legendary Artifact"):
        return
    start=4 if creature else 3
    rest=lines[start:-1]
    if not rest or any(not k.startswith("K:") for k in rest[:-1]):
        return
    keys=[k[2:] for k in rest[:-1]]
    if len(set(keys))!=len(keys) or set(keys)-KEYS or keys and not creature:
        return
    *base,printed=lines[-1][7:].split("\\n")
    if sorted(x.strip() for x in clean(",".join(base)).split(",") if x.strip())!=sorted(k.lower() for k in keys):
        return
    line=rest[-1]
    if line.startswith("S:"):
        spec=continuous(line,printed)
        if not spec:
            return
        event,target,ops=spec
    elif m:=re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ (Any|[CWUBRG]) \| SpellDescription\$ (.*)",line):
        mana=m[1]
        desc="Add one mana of any color." if mana=="Any" else "Add {"+mana+"}."
        if m[2]!=desc or printed!="{T}: "+desc:
            return
        event,target,ops="mana_source",mana,[["Mana",1,0]]
    else:
        return
    rule=localized().get(lines[0][5:],"").split("\\n")[-1]
    if not re.search(r"[\u4e00-\u9fff]",rule) or re.search("[a-zA-Z]{3,}",rule):
        return
    return dict(kind="Modular",event=event,target=target,ops=ops,keys=sorted(keys),trigger=rule,
                lines=lines[1:start],creature=creature)
