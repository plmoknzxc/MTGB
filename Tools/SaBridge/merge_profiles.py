"""Reversible, meld and mutating cards keep their own physical printings."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json
import re

CASE = "wire::zenith_tests::merge_resolution"
DIGEST = "97ca1f7fa9ff3c26306552fc3f3845b0958d91a7bdf5b4d798d95a0df5d56f33"
MODES = {"Mutate": [], "Meld": ["Meld"], "Flip": ["Flip"]}


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


@lru_cache(None)
def cases():
    data = Path(__file__).with_name("merge_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Review changed alternate layout scenarios")
    rows, keys = {}, set()
    for seq, line in enumerate(data.splitlines(), 34335):
        r = json.loads(line)
        n = r["name"]
        if (r["seq"] != seq or n in rows
                or r["family"] not in ("meld", "flip", "mutate")
                or r["key"] not in r["printings"] or keys.intersection(r["printings"])
                or len(set(r["printings"])) != len(r["printings"])
                or len(r["faces"]) != 1 + int(r["group"] == "Flip" or n == r.get("primary"))
                or len(r["faces"]) != len(r["names"])
                or r["faces"][0] != n or r["names"][0] != r["zh"]
                or any(not re.search("[一-鿿]", k) for k in r["names"])
                or r.get("play_fixture", r["fixture"])["players"][0]["hand"][:1] != [n]):
            raise ValueError("Invalid alternate layout fixture " + n)
        rows[n] = r
        keys.update(r["printings"])
    if len(rows) != 68 or len(keys) != 196:
        raise ValueError("Incomplete alternate layout batch")
    return rows


def runtime(name, script):
    r = cases().get(name)
    if not r:
        return script
    live = r.get("replacement", script)
    if (sha(script) != r["script_sha256"] or sha(live) != r["trial_sha256"]
            or re.findall("^Name:(.+)$", live, re.M) != r["faces"]
            or re.findall("^AlternateMode:(.+)$", live, re.M) != MODES[r["group"]]):
        raise ValueError("Unreviewed alternate layout source " + name)
    return live


def register(scripts, zh):
    for name, row in cases().items():
        script, = scripts[name]
        runtime(name, script)
        for k, label in zip(row["faces"], row["names"]):
            if zh.get(k) != label:
                raise ValueError("Changed alternate layout label " + k)


def verify_printing(name, record):
    row = cases()[name]
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != ("None" if row["group"] == "Mutate" else row["group"])
            or row["identity"].get(record["key"]) != sha(json.dumps(record["faces"], sort_keys=True))):
        raise ValueError("Review alternate layout printing " + record["key"])


def layout(name, key):
    row = cases()[name]
    if key not in row["printings"]:
        raise ValueError("Unreviewed layout " + key)
    return row["group"].lower()


def reviewed(card):
    row = cases().get(card["name"])
    if not row or card["prints"] != dict.fromkeys(row["printings"], "other_layout") or card["zh"] != row["zh"]:
        return False
    return card["script_sha256"] == row["script_sha256"] and card["probe"] == "loaded"


def rules(row, translations):
    def text(n):
        label = translations[n].replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", label):
            raise ValueError("Untranslated alternate layout " + n)
        return label
    front = text(row["name"])
    fields = {}
    if len(row["faces"]) == 2:
        fields.update(ReverseName=row["names"][1], ReverseRules=text(row["faces"][1]))
    return front, fields
