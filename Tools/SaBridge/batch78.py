"""Per-script review. A previously deferred layout is not a blanket admission."""
from pathlib import Path
import json

REVIEW = json.loads(Path(__file__).with_name("review78.json").read_text(encoding="utf8"))


def reviewed(row):
    record = REVIEW.get(row["name"])
    return bool(record and all(row.get(k) == v for k, v in record.items()))


def prototype(name, key):
    return REVIEW.get(name, {}).get("prints", {}).get(key) == "other_layout"


def profile(script):
    from auto_family import fingerprint
    lines = script.strip().splitlines()
    name = lines[0][5:]
    if name not in REVIEW or REVIEW[name]["script_sha256"] != fingerprint(script):
        return
    creature = "Creature" in lines[2].split()
    fields = lines[1:3] + [x for x in lines if x.startswith("PT:")]
    keys = sorted(x[2:] for x in lines if x.startswith("K:"))
    cost = ""
    target = "Vanilla"
    ops = [[target, 0, 0]]
    for line in lines:
        if line.startswith("K:Prototype:"):
            _, _, cost, power, toughness = line.split(":")
            target = "Prototype"
            ops = [[target, int(power), int(toughness)]]
        if line.startswith("A:AB$ Mana"):
            target = "Mana"
            cost = "T"
            ops = [[line.split("Produced$ ")[1].split(" |")[0], 1, 0]]
    return dict(kind="Modular", event="nonland", target=target, ops=ops, keys=keys,
                cost=cost, creature=creature, lines=fields, trigger="")
