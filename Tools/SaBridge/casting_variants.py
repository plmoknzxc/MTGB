"""Combine an independently checked hand action with a normal spell profile."""
import re
from modular import localized


def cycling(script):
    lines=script.strip().splitlines()
    branches=[l for l in lines if l.startswith(("K:Cycling:", "K:TypeCycling:"))]
    if len(branches)!=1 or not lines[-1].startswith("Oracle:"):
        return
    branch=branches[0]
    m=re.fullmatch(r"K:(?:Cycling|TypeCycling:(Basic|Swamp)):([1-9]|(?:[1-9] )?[WUBRG])",branch)
    if not m:
        return
    kind,price=m.groups()
    symbols="".join("{"+s+"}" for s in price.split())
    noun={"Basic":"a basic land","Swamp":"a Swamp"}
    heading={None:"Cycling","Basic":"Basic landcycling","Swamp":"Swampcycling"}[kind]+" "+symbols
    rule="Draw a card." if not kind else ("Search your library for "+noun[kind]+
        " card, reveal it, put it into your hand, then shuffle.")
    base,sep,last=lines[-1][7:].rpartition(r"\n")
    if not sep or last not in (heading, f"{heading} ({symbols}, Discard this card: {rule})"):
        return
    text,sep,extra=localized().get(lines[0][5:],"").rpartition(r"\n")
    if not sep or not extra.replace(" ","").startswith({None:"循环","Basic":"循环基本地","Swamp":"循环沼泽"}[kind]+symbols):
        return
    from target_chain import targeted, COMBAT_TARGETS
    normal="\n".join([l for l in lines[:-1] if l!=branch]+["Oracle:"+base])
    spec=targeted(normal, text)
    if (not spec or spec["event"] not in ("target_enter","target_spell")
            or spec["target"] in COMBAT_TARGETS or spec["ops"][0][0]=="Recover"):
        return
    return dict(spec, cycling=price, search=kind)
