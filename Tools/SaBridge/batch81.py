"""Vehicles with audited tap costs, optional cycling or one mana ability."""
import re

ANY = "Add one mana of any color."
MANA = {
    "Any": ANY,
    "Any | IsPresent$ Card.Self+Creature": ANY+" Activate only if this permanent is a creature.",
    "C | RestrictValid$ Spell.Artifact,Activated.Artifact":
        "Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source.",
}


def profile(script):
    lines = script.strip().splitlines()
    if (len(lines)<6 or lines[2]!="Types:Artifact Vehicle"
            or not re.fullmatch(r"ManaCost:[1-7](?: [WUR])?",lines[1])
            or not re.fullmatch(r"PT:[1-9]/[1-9]\d?",lines[3])):
        return
    body = lines[4:-1]
    keys, rules = [], []
    while body and body[0] in {"K:"+k for k in ("Haste","First Strike","Trample","Vigilance","Flying","Menace")}:
        keys.append(body.pop(0)[2:])
    if keys:
        rules.append(", ".join(keys).capitalize())
    mana = ""
    for kind, text in MANA.items():
        if body and body[0]==f"A:AB$ Mana | Cost$ T | Produced$ {kind} | SpellDescription$ {text}":
            mana = kind
            rules.append("{T}: "+text)
            body.pop(0)
            break
    if not body or not re.fullmatch(r"K:Crew:[1-6]",body[0]):
        return
    need=int(body.pop(0)[-1])
    rules.append(f"Crew {need} (Tap any number of creatures you control with total power {need} or more: This Vehicle becomes an artifact creature until end of turn.)")
    cycle = ""
    if body:
        if mana or body not in (["K:Cycling:R"],["K:Cycling:2"]):
            return
        cycle=body[0][-1]
        rules.append("Cycling {%s} ({%s}, Discard this card: Draw a card.)"%(cycle,cycle))
    oracle=lines[-1].replace("Menace (This creature can't be blocked except by two or more creatures.)","Menace")
    if oracle!="Oracle:"+r"\n".join(rules):
        return
    return dict(kind="Modular",event="nonland",target="Crew",ops=[["Crew",need,0]],
                keys=keys,cost="",creature=False,lines=lines[1:4],cycle=cycle,mana=mana,
                trigger=f"搭载{need}。此载具成为神器生物直到回合结束。")
