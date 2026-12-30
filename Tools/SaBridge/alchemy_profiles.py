"""Exact digital rebalances. Keep their A- printing, script and displayed faces distinct."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json
import re

CASE = "wire::zenith_tests::alchemy_resolution"
DIGEST = "3a368b3c3fe957ce11d6095d8a21d74f03cca9daeea9f2bc0aac748bef58004b"
MODES = {"None": [], "Modal": ["Modal"], "Transform": ["DoubleFaced"], "Adventure": ["Adventure"]}
# The local printing uses this spelling, while SA spells the Adventure correctly.
FACE_ALIAS = {"A-Tyr's Blesing": "A-Tyr's Blessing"}


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


@lru_cache(None)
def cases():
    data = Path(__file__).with_name("alchemy_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Review changed rebalance scenarios")
    rows, keys = {}, set()
    for seq, line in enumerate(data.splitlines(), 34107):
        r = json.loads(line)
        n = r["name"]
        if (r["seq"] != seq or n in rows or not n.startswith("A-")
                or r["family"] not in ("moon", "dawn", "dusk")
                or r["key"] not in r["printings"] or keys.intersection(r["printings"])
                or len(set(r["printings"])) != len(r["printings"])
                or len(r["faces"]) != 1 + len(MODES[r["group"]])
                or len(r["faces"]) != len(r["names"])
                or r["faces"][0] != n or r["names"][0] != r["zh"]
                or any(not re.search("[一-鿿]", k) for k in r["names"])
                or r.get("play_fixture", r["fixture"])["players"][0]["hand"][:1] != [n]):
            raise ValueError("Invalid rebalance fixture " + n)
        rows[n] = r
        keys.update(r["printings"])
    if len(rows) != 228 or len(keys) != 233 or sum("local" in r for r in rows.values()) != 14:
        raise ValueError("Incomplete rebalance batch")
    return rows


def runtime(name, script):
    r = cases().get(name)
    if not r:
        return script
    live = r.get("replacement", script)
    if (sha(script) != r["script_sha256"] or sha(live) != r["trial_sha256"]
            or re.findall("^Name:(.+)$", live, re.M) != [FACE_ALIAS.get(k, k) for k in r["faces"]]
            or re.findall("^AlternateMode:(.+)$", live, re.M) != MODES[r["group"]]):
        raise ValueError("Unreviewed rebalance source " + name)
    return live


def register(scripts, zh):
    for name, row in cases().items():
        if "local" in row:
            if scripts.get(name):
                raise ValueError("Review new upstream rebalance " + name)
            scripts[name] = [row["local"]]
        script, = scripts[name]
        runtime(name, script)
        for k, label in zip(row["faces"], row["names"]):
            if zh.get(k) != label:
                raise ValueError("Changed rebalance label " + k)


def verify_printing(name, record):
    row = cases()[name]
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != row["group"]
            or row["identity"].get(record["key"]) != sha(json.dumps(record["faces"], sort_keys=True))):
        raise ValueError("Review rebalance printing " + record["key"])


def admit(path, modules, index, seen):
    if not cases().keys() <= modules.keys():
        raise ValueError("Incomplete rebalance profiles")
    todo = {key: name for name, r in cases().items() for key in r["printings"]}
    if todo.keys() & (seen | index.keys()):
        raise ValueError("Rebalance printing moved to search")
    with path.open(encoding="utf-8-sig") as h:
        for line in h:
            record = json.loads(line)
            key = record["key"]
            if key in todo:
                name = todo.pop(key)
                verify_printing(name, record)
                index[key] = name
    if todo:
        raise ValueError("Missing rebalance printing " + min(todo))


def reviewed(card):
    row = cases().get(card["name"])
    if not row or card["prints"] != dict.fromkeys(row["printings"], "outside_search") or card["zh"] != row["zh"]:
        return False
    if "local" in row:
        return card["script_sha256"] is None and card["probe"] == "unmatched"
    return card["script_sha256"] == row["script_sha256"] and card["probe"] == "loaded"


def rules(row, translations):
    def text(n):
        label = translations[n].replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", label):
            raise ValueError("Untranslated rebalance " + n)
        return label
    front = text(row["name"])
    fields = {}
    if row["group"] != "None":
        back = text(row["faces"][1])
        if row["group"] in ("Modal", "Transform"):
            fields.update(ReverseName=row["names"][1], ReverseRules=back)
        if row["group"] in ("Modal", "Adventure"):
            fields.update(FrontSpell=row["names"][0], SideSpell=row["names"][1],
                          FrontRules=front, SideRules=back)
    return front, fields
