"""Regular and mega morphs with a printed mana-only turn-up cost."""
import re
from batch76 import BASIC


def profile(script):
    lines = script.strip().splitlines()
    if len(lines)<6 or "Creature" not in lines[2][6:].split() or not lines[-1].startswith("Oracle:"):
        return
    if not re.fullmatch(r"ManaCost:\d+(?: [WUBRG])*|ManaCost:[WUBRG](?: [WUBRG])*",lines[1]):
        return
    if not re.fullmatch(r"PT:\d+/\d+",lines[3]) or any(not l.startswith("K:") for l in lines[4:-1]):
        if re.fullmatch(r"PT:\d+/\d+",lines[3]):
            return restricted_mana(lines)
        return
    keys = [l[2:] for l in lines[4:-1]]
    special = [k for k in keys if k not in BASIC | {"Defender","Hexproof"}]
    if len(special)!=1 or not re.fullmatch(r"(?:Mega)?morph:(?:\d+|[WUBRG])(?: [WUBRG])*",special[0],re.I):
        return
    tag,cost = special[0].split(":")
    if tag not in ("Morph","Megamorph") or tag+" "+"".join("{"+s+"}" for s in cost.split()) not in lines[-1]:
        return
    return dict(kind="Modular", event="nonland", target="Morph", ops=[[tag,int(tag=="Megamorph"),0]],
                keys=sorted(keys), cost=cost, creature=True, lines=lines[1:4], trigger="")

# Restriction and actual spending must be verified independently of the output.
RESTRICTIONS = {
    "Spell.Artifact,Activated", "Spell.Creature", "Spell.Artifact,Activated.Artifact",
    "Spell.Elemental,Spell.Planeswalker.Chandra", "Spell.Dwarf,Spell.Equipment,Spell.Saga",
    "CantCastNonArtifactSpells", "Spell.Instant,Spell.Sorcery", "Spell.Dinosaur,Activated.Dinosaur",
    "Spell.Artifact", "Activated", "Spell.Colorless,Activated",
    "Activated.Artifact"
}


def restricted_mana(lines):
    rows = [l for l in lines[4:-1] if not l.startswith("K:")]
    keys = sorted(l[2:] for l in lines[4:-1] if l.startswith("K:"))
    if len(rows)!=1 or set(keys) - BASIC - {"Defender"}:
        return
    combo = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ (?:Combo )?Any \| Amount\$ 2 \| RestrictValid\$ Spell.Elemental,Activated.Elemental \| SpellDescription\$ (Add two mana in any combination of colors\. Spend this mana only to cast Elemental spells or activate abilities of Elemental(?:s| sources)\.)",rows[0])
    if combo and lines[-1]=="Oracle:{T}: "+combo[1] and not keys:
        return dict(kind="Modular", event="nonland", target="Mana", ops=[["Any",2,0]],
                    keys=[],cost="T",creature=True,lines=lines[1:4],trigger="",mixed=True)
    limit = re.fullmatch(r"A:AB\$ Mana \| Cost\$ 1 \| Produced\$ (Any|Combo B G U|Combo G U R) \| ActivationLimit\$ 1 \| SpellDescription\$ (Add .+\. Activate only once each turn\.)",rows[0])
    if limit and lines[-1].endswith("{1}: "+limit[2]):
        output = limit[1].removeprefix("Combo ").replace(" ","")
        expected = "one mana of any color" if output=="Any" else "{%s}, {%s}, or {%s}" % tuple(output)
        if limit[2]=="Add "+expected+". Activate only once each turn.":
            return dict(kind="Modular", event="nonland", target="Mana", ops=[["Any",1,0]],
                        keys=keys, cost="1", creature=True, lines=lines[1:4],trigger="",limitColors=output)
    m = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ (Any|[WUBRGC]|C U)(?: \| (Amount\$ 2|Each\$ 3))? \| RestrictValid\$ ([\w.,]+) \| SpellDescription\$ (Add .+)",rows[0])
    if not m:
        return
    color, amount, restriction, oracle=m.groups()
    amount = amount[-1] if amount else None
    if restriction not in RESTRICTIONS or not lines[-1].endswith("{T}: "+oracle):
        return
    # "Any" with Amount$ 2 produces two of one color. Mixed pairs need
    # a different choice menu and cannot use this producer profile.
    add = {None:"one mana of any color","2":"two mana of any one color","3":"three mana of any one color"}[amount] if color=="Any" else (
        "".join("{"+x+"}" for x in color.split())*int(amount or 1))
    if not oracle.startswith(("Add "+add+". Spend this mana only to ", "Add "+add+". This mana can't be spent to ")):
        return
    return dict(kind="Modular", event="nonland", target="Mana", ops=[[color.replace(" ",""),int(amount or 1),0]],
                keys=keys, cost="T", creature=True, lines=lines[1:4], trigger="")
