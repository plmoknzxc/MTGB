"""Reviewed creature Auras. Keep the regular Aura targeting and AI path."""
import csv
import hashlib
from pathlib import Path

with Path(__file__).with_name("aura_cases.tsv").open(encoding="utf8") as f:
    CASES = {row["name"]: row for row in csv.DictReader(f, delimiter="\t")}

STRIP = {"freeze", "strip", "Bird", "Frog", "Coward", "Fish", "Citizen"}
BASE = STRIP | {"set", "base"}


def profile(script):
    if "\nK:Enchant:Creature" not in script:
        return
    from modular import localized
    lines = script.strip().splitlines()
    name = lines[0].removeprefix("Name:")
    case = CASES.get(name)
    if not case or case["sha256"] != hashlib.sha256(script.encode()).hexdigest():
        return
    mode = case["mode"]
    good = mode not in STRIP | {"base", "bad", "noblock", "Zombie", "steal", "pacify", "arrest", "noattack", "pacify_gain"}
    rules = localized()[name].split(r"\n")
    life = {"favor_gain": 3, "favor_loss": -1, "pacify_gain": 2}.get(mode)
    effect = (" " if life else r"\n").join(rules[1:]).split(" (")[0]
    return dict(kind="CreatureAura", creature=False, trigger="结附于生物。" + effect,
                lines=lines[1:3], good=good, base=mode in BASE,
                **({"life": life, "entry": rules[1]} if life else {}),
                power=int(case["power"]), toughness=int(case["toughness"]))
