"""Reviewed one-action witnesses. Do not generalize an operation to unknown costs or targets."""
import hashlib
import json
from pathlib import Path

CASES = json.loads(Path(__file__).with_suffix(".json").read_bytes())


def profile(script):
    name = script.partition("\n")[0].removeprefix("Name:")
    if name not in CASES:
        return
    from modular import localized
    digest, event, op, x, y, keyword = CASES[name]
    if hashlib.sha256(script.encode()).hexdigest() != digest:
        raise ValueError("Recheck single-action witness for " + name)
    lines = script.splitlines()
    if event == "spell" and op == "tap":
        # Keep the printed Arcane subtype. The homogeneous range suite tests 0..3
        # targets, duplicates, stale options and both ends of the selection.
        import range_spells
        spec = range_spells.profile(script.replace("Types:Sorcery Arcane", "Types:Sorcery"))
        if not spec or spec["ops"] != [["Range", 0, x], ["Tap", 0, 0]]:
            raise ValueError("Range witness changed for " + name)
        spec["lines"] = lines[1:3]
        return spec
    creature = "Creature" in lines[2].split(":", 1)[1].split()
    rules = localized()[name].replace(r"\n", "\n")
    ability = next((l for l in rules.splitlines() if any(t in l for t in
                    ("当", "每逢", "开始时", "：", "每位", "每有"))), rules)
    if not any("\u4e00" <= ch <= "\u9fff" for ch in ability) or (
            "OptionalDecider$ You" in script and "你可以" not in ability):
        raise ValueError("Missing Chinese prompt for " + name)
    keys = [line[2:] for line in lines if line.startswith("K:")]
    return dict(kind="Modular", event="single166", target=event, ops=[[op,x,y],[keyword,0,0]],
                creature=creature, keys=keys, trigger=ability, lines=lines[1:4 if creature else 3])
