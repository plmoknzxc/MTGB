"""Reviewed one-ability scripts with independent expected outcomes."""
from pathlib import Path
import re

from auto_family import fingerprint
from modular import localized


def load():
    cases = {}
    for row in Path(__file__).with_suffix(".tsv").read_text(encoding="utf8").splitlines():
        name, event, target, expected, digest = row.split("\t")
        if name in cases:
            raise ValueError(name)
        cases[name] = (event, target, expected, digest)
    return cases


CASES = load()


def operation(value):
    if match := re.fullmatch(r"p(-?\d+)/(-?\d+)", value):
        return ["Pump", int(match[1]), int(match[2])]
    if match := re.fullmatch(r"(Adapt|Monstrosity|Draw)([1-9])", value):
        return [match[1], int(match[2]), 0]
    if value == "minusCounter":
        return ["PutCounter", -1, -1]
    if value in ("counter", "doubleCounter"):
        count = 1 if value == "counter" else 2
        return ["PutCounter", count, count]
    if match := re.fullmatch(r"(player|hit|controller|DealDamage)(\d+)", value):
        return [match[1], int(match[2]), 0]
    return [value, 0, 0]


def profile(script):
    name = script.partition("\n")[0][5:]
    if name not in CASES:
        return
    event, target, expected, digest = CASES[name]
    if digest != fingerprint(script):
        raise ValueError(f"Review combat script: {name}")
    lines = script.strip().splitlines()
    text = localized().get(name, "").replace(r"\n", "\n")
    keys = [line[2:] for line in lines if line.startswith("K:")]
    if keys:
        labels = {"Flying":"飞行", "Trample":"践踏", "Haste":"敏捷", "Reach":"延势",
                  "Vigilance":"警戒", "Flash":"闪现", "Deathtouch":"死触"}
        if any(k not in labels for k in keys):
            return
        # Only the reviewed Cockatrice profile currently combines native abilities.
        if len(keys)>1 and keys!=["Flash","Flying","Deathtouch"]:
            return
        remaining = list(keys)
        while remaining:
            prefix, sep, text = text.partition("\n")
            if not sep:
                return
            for word in prefix.split("，") if not re.search("[（(]",prefix) else [prefix]:
                if not remaining:
                    return
                k = remaining.pop(0)
                suffix = r"(?: [（(].*[）)])?" if k in ("Trample","Flash") else ""
                if not re.fullmatch(labels[k]+suffix, word):
                    return
    text = text.replace("\n", " ")
    if not re.search(r"[\u4e00-\u9fff]", text) or re.search(r"[a-zA-Z]{3,}", text):
        return
    creature = "Creature" in lines[2][6:].split()
    extra = {}
    if event in ("target_activate","bloodrush"):
        cost, sep, text = text.partition("：")
        if not cost or not sep or not text:
            return
        extra["cost"] = cost
        raw = script.split(" | Cost$ ", 1)[1].split(" | ", 1)[0]
        if event == "bloodrush":
            if "ActivationZone$ Hand" not in script or not raw.endswith("Discard<1/CARDNAME>"):
                return
        elif choice := re.search(r"(Sac|Discard|PayLife|tapXType)<([^/>]+(?:/[^/>]+)?)", raw):
            kind, selector = choice.groups()
            if selector == "1/CARDNAME":
                extra["sacrifice"] = True
            else:
                extra["payment"] = f"{kind}<{selector}>"
                count, _, _ = selector.partition("/")
                if kind in ("Sac", "tapXType") and int(count) > 1:
                    extra["paymentCount"] = int(count)
        if "SorcerySpeed$ True" in script:
            extra["sorcery"] = True
        if "ActivationPhases$ Upkeep->BeginCombat" in script:
            extra["precombat"] = True
    random_cost = re.search(r"Discard<([12])/(?:Random(?:/[^>]*)?|Card/(?:random|card at random))>", script)
    if random_cost:
        extra.pop("payment",None)
        extra["randomDiscard"] = int(random_cost[1])
    if "LifeTotalHalfUp" in script:
        extra["halfLife"] = True
    if "ActivationPhases$ Upkeep |" in script and "PlayerTurn$ True" in script:
        extra["ownUpkeep"] = True
    if "Duration$ Permanent" in script and "KW$ Horsemanship" in script:
        extra["permanentPump"] = True
    if "ReplaceDyingDefined$ Targeted" in script:
        extra["exileDying"] = True
    if target in ("Dwarf.Creature","Creature.Elf","Ninja","Creature.Elf,Creature.Soldier"):
        extra["tribe"] = target.replace("Creature","").strip(".").split(",")[0]
    if target.startswith(("Merfolk.", "Vampire.", "Creature.Vampire", "Creature.Assembly-Worker", "Robot")):
        extra["tribe"] = target.removeprefix("Creature.").split("+")[0].split(".")[0]
    return dict(kind="Modular", event=event, target=target, trigger=text,
                ops=[operation(x) for x in expected.split(",")], keys=keys,
                creature=creature, lines=lines[1:4 if creature else 3], **extra)
