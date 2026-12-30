"""Replay the nonland keyword/mana backlog against a pinned inventory, never approve it."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from catalog import load_sources


def eligible(script):
    rows = [s.strip() for s in script.splitlines() if s.strip() and not s.strip().startswith("#")]
    types = [s[6:].split() for s in rows if s.startswith("Types:")]
    if len(types) != 1 or "Land" in types[0]:
        return False
    other = [s for s in rows if s.partition(":")[0] not in {
        "Name", "Types", "ManaCost", "PT", "Colors", "Oracle", "Defense", "Loyalty", "K"}]
    return all(s.startswith("A:AB$ Mana |") for s in other) or all(
        s.startswith("A:SP$ Mana |") for s in other)


def probe(checkout, baseline, executable, out):
    _, scripts, tokens, _, local, _ = load_sources(checkout)
    available = {n: values[0] for n, values in scripts.items() if len(values)==1}
    available.update(local)
    scope = {}
    with (baseline/"cards.jsonl").open(encoding="utf8") as f:
        for row in map(json.loads, f):
            name = row["name"]
            if row["status"]=="active" or name not in available:
                continue
            script = available[name]
            if sha256(script.encode()).hexdigest()!=row["script_sha256"]:
                raise ValueError(f"changed script: {name}")
            if eligible(script):
                scope[name] = script
    out.mkdir(exist_ok=True, parents=True)
    result = subprocess.run([executable], input=json.dumps([scope,tokens]).encode(),
                            check=True, capture_output=True)
    (out/"nonland.log").write_bytes(result.stderr)
    lines = result.stdout.splitlines()
    data = {v["name"]:v["result"] for v in map(json.loads,lines)}
    if scope.keys()!=data.keys() or len(lines)!=len(scope):
        raise ValueError("Missing, foreign or duplicate trial")
    for name, value in [("scope",scope), ("nonland",data)]:
        (out/(name+".json")).write_text(json.dumps(value,ensure_ascii=False,indent=1), encoding="utf8")
    print(len(data),Counter(r["stage"] for r in data.values()))


if __name__=="__main__":
    args = argparse.ArgumentParser(description=__doc__)
    for option in ["checkout","baseline","executable","out"]:
        args.add_argument("--"+option,type=Path,required=True)
    probe(**vars(args.parse_args()))
