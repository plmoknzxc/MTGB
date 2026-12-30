"""Reviewed event windows from the Limited sample and identical rule families."""
from pathlib import Path
import re

from auto_family import fingerprint
from modular import localized

CASES = {}
for line in Path(__file__).with_suffix(".tsv").read_text(encoding="utf8").splitlines():
    name, window, digest = line.split("\t")
    if name in CASES:
        raise ValueError(name)
    CASES[name] = (window, digest)


def profile(script):
    name = script.partition("\n")[0][5:]
    if name not in CASES:
        return
    window, digest = CASES[name]
    if digest != fingerprint(script):
        raise ValueError(f"Recheck Limited window for {name}")
    lines = script.strip().splitlines()
    text = localized().get(name, "").replace(r"\n", " ")
    if not re.search(r"[\u4e00-\u9fff]", text) or re.search(r"[a-zA-Z]{3,}", text):
        return
    creature = "Creature" in lines[2][6:].split()
    cost = ""
    if window in {"Tunneler", "Satchel"}:
        cost, sep, text = text.partition("：")
        if not sep or cost != ("{2}，{T}" if name in {"Sneaking Guide", "Druidic Satchel"} else "{T}"):
            return
    if window in {"DamageMill", "Angel"}:
        text = localized()[name].split(r"\n")[-1]
    if window in {"ElfMana", "Crown", "Shift", "SelfUntap", "Cradle", "BounceSelf", "DoubleLoot", "SnowSlip", "SnowLoot", "Bazaar", "PhyrexianSlip", "LootTap", "Slip", "SlipTarget", "PreventNext", "PingBoth", "LureAttack", "DiscardZombie", "ArcticBoost", "Bottle", "IslandSlip", "SacRegen", "Gnaw", "Clock", "Apostle", "Hauler", "VoidStalker"}:
        text = localized()[name].split(r"\n")[-1] if window != "Shift" else text
        cost, sep, text = text.partition("：")
        if not sep:
            raise ValueError(name)
    if window in {"Vampire", "Collapse", "Ghoul", "XEntry"}:
        text = next((r for r in localized()[name].split(r"\n") if "维持" in r), localized()[name].split(r"\n")[-1])
    if window == "ArborUntap":
        cost, sep, text = text.partition("：")
        if cost != "{T}" or not sep:
            return
    return dict(cost=cost, kind="Modular", event="limited_window", target=window,
                ops=[[window, 0, 0]], trigger=text, keys=[], creature=creature,
                lines=lines[1:4 if creature else 3])
