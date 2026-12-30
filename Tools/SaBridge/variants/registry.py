"""Validate command-zone material separately from main-deck printings."""
from collections import Counter
from pathlib import Path
import json
from hashlib import sha256

HERE = Path(__file__).resolve().parent
SPECIAL = "f7c6acb02fff7fa4e718ca2edb959bfa05339ff8bc63f2a5a71358a9ff1c8b1e"


def digest(text):
    return sha256(text.encode("utf8")).hexdigest()


def prepare(scripts):
    if digest((HERE/"tokens.json").read_text(encoding="utf8")) != "7ee7a3b3e11e1614d68f652c46d6439fc8f0de82670b275e370cc9c0bb8f59f9":
        raise ValueError("Auxiliary token scripts changed")
    data = (HERE/"special.jsonl").read_text(encoding="utf8")
    if digest(data) != SPECIAL:
        raise ValueError("Variant manifest changed, review identity and effects")
    names, keys = {}, set()
    for line in data.splitlines():
        r = json.loads(line)
        name = r["name"]
        if name in names or not r["zh"] or not r["printings"] or keys.intersection(r["printings"]):
            raise ValueError("Duplicate or missing variant identity " + name)
        keys.update(r["printings"])
        group = scripts.get(name, [])
        original = group[0] if len(group)==1 else None
        if len(group)>1 or (digest(original) if original else None) != r["source_sha256"]:
            raise ValueError("Variant source changed " + name)
        text = r.get("script", original)
        if r["kind"] == "Vanguard":
            lines = text.splitlines(keepends=True)
            if lines[2] != "Types:Vanguard\n":
                raise ValueError("Missing Vanguard type " + name)
            for lo, hi, block in r.get("changes", []):
                lines[lo:hi] = block.splitlines(keepends=True)
            lines.insert(3, "HandLifeModifier:{hand:+d}/{life:+d}\n".format(**r))
            text = "".join(lines)
        if not text.startswith("Name:"+name+"\n") or digest(text) != r["sha256"]:
            raise ValueError("Variant rules changed " + name)
        names[name] = dict(r, script=text)
    if len(keys)!=705 or Counter(r["kind"] for r in names.values())!=dict(
            Plane=159, Phenomenon=14, Scheme=102, Vanguard=106, Host=17, Conspiracy=25, Attraction=23, Contraption=45):
        raise ValueError("Incomplete alternative-zone coverage")
    check_table_cards(set(names), keys)
    return names


# Simulation-only fixtures are not deck approvals. Check each physical variant
# before compiling the four-seat scenarios against the installed catalog.
TABLE_INPUTS = {
    "unusual_cases.jsonl": ("4439ec51940f745143242e08d41f5d016ebc8f6a77a866152f4e96a757471084", 84),
    "overrides.jsonl": ("2957017caa0295aeb8ad74fbcccd87b7eb1517ebbff33c0526afc325049d79ad", 94),
    "astral.jsonl": ("d07e8ebcb10ddcbb9400457226f7df4a425efc17805391f518f67f0af31ae636", 3),
}


def check_table_cards(names, keys):
    for filename, (expected, count) in TABLE_INPUTS.items():
        text = (HERE/filename).read_text(encoding="utf8")
        if digest(text) != expected or len(text.splitlines()) != count:
            raise ValueError("Review changes to " + filename)
        for line in text.splitlines():
            row = json.loads(line)
            name = row["name"]
            prints = row.get("keys", row.get("printings"))
            if (not prints or name in names or keys.intersection(prints)
                    or len(set(prints)) != len(prints) or row.get("gap")):
                raise ValueError("Invalid table card " + name)
            variants = row.get("variants", {})
            if variants and set(variants) != set(prints):
                raise ValueError("Missing print-specific scripts for " + name)
            for script in [row["script"], *variants.values()]:
                if not script.startswith("Name:" + name + "\n"):
                    raise ValueError("Wrong script identity for " + name)
            names.add(name)
            keys.update(prints)
    if len(names) != 672 or len(keys) != 953:
        raise ValueError("Incomplete table and auxiliary card coverage")
