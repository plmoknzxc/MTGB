"""Assemble five-color specialize fixtures directly from the pinned SA checkout.

These are probe inputs only. They never grant admission or replace card data.
"""
import hashlib
import json
from pathlib import Path
from sys import argv

from catalog import load_sources
from complex_mana import SCOPE
import viconia

COLORS = ("WHITE", "BLUE", "BLACK", "RED", "GREEN")
FACES = {
    viconia.NAME: viconia.SUFFIXES,
    "Jaheira, Harper Emissary": ("Heroic Harper", "Insightful Harper", "Ruthless Harper", "Stirring Harper", "Merciful Harper"),
    "Karlach, Raging Tiefling": ("Tiefling Zealot", "Tiefling Spellrager", "Tiefling Punisher", "Tiefling Berserker", "Tiefling Guardian"),
    "Wilson, Bear Comrade": ("Urbane Bear", "Subtle Bear", "Fearsome Bear", "Ardent Bear", "Majestic Bear"),
}


def assemble(name, scripts):
    """A missing or ambiguous face must prevent a partial specialization."""
    front, = scripts[name]
    if hashlib.sha256(front.encode()).hexdigest() != (viconia.FRONT if name==viconia.NAME else SCOPE[name]):
        raise ValueError(f"Recheck {name}")
    pieces = [front.strip(), "AlternateMode:Specialize"]
    faces = []
    base = "B" if name==viconia.NAME else "R" if name.startswith("Karlach,") else "G"
    for color, suffix, symbol in zip(COLORS, FACES[name], "WUBRG", strict=True):
        face = name.split(",")[0] + ", " + suffix
        if name==viconia.NAME:
            if scripts.get(face):
                raise ValueError("Reconcile upstream face before using supplement: "+face)
            body=viconia.variant(symbol,suffix)
        else:
            body, = scripts[face]
        cost = body.splitlines()[1].removeprefix("ManaCost:").split()
        if sorted(cost) != sorted(["1", base, symbol]) or not body.startswith("Name:" + face + "\n"):
            raise ValueError(f"Unexpected {color} face for {name}")
        faces.append(face)
        pieces.extend(["SPECIALIZE:" + color, body.strip()])
    return dict(name=name, faces=faces, script="\n".join(pieces) + "\n")


if __name__ == "__main__":
    rev, scripts, tokens, *_ = load_sources(Path(argv[1]))
    data = dict(engine=rev, cards=[assemble(n, scripts) for n in FACES],
                knight=tokens["w_2_2_knight"])
    Path(argv[2]).write_text(json.dumps(data, ensure_ascii=False), encoding="utf8")
