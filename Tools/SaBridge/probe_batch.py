"""Offline triage. A successful cast is never an admission certificate."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

from catalog import load_sources
from migration import digest, encode

BASIC = dict(zip("WUBRG", "Plains Island Swamp Mountain Forest".split()))
CREATURE = re.compile(
    r"Name:(.+)\nManaCost:((?:[1-9]|[WUBRG])(?: [WUBRG])*)\n"
    r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+\nPT:(\d+)/([1-9]\d*)\n"
    r"(?:K:.*\n)*(?:A:AB\$ .*\n|T:.*\nSVar:.*\n)?Oracle:.*\n?")


def trials(cards, scripts):
    batch = {}
    seen = set()
    for c in cards:
        if c["status"] != "candidate":
            continue
        name = c["name"]
        script, = scripts[name]
        if digest(script.encode()) != c["script_sha256"] or name in seen:
            raise ValueError(f"Duplicate or stale candidate {name}")
        seen.add(name)
        match = CREATURE.fullmatch(script)
        if not match:
            continue
        if match[1] != name:
            raise ValueError(name)
        lands = []
        for item in match[2].split():
            lands.extend(["Forest"] * int(item) if item.isdigit() else [BASIC[item]])
        batch[name] = dict(name=name, script=script, lands=lands, pt=[int(match[3]), int(match[4])])
    return batch


def classify(batch, results):
    seen = {}
    for row in results:
        name = row["name"]
        if name in seen or name not in batch:
            raise ValueError(f"Unexpected trial {name}")
        seen[name] = row["result"]
    if not batch or seen.keys() != batch.keys():
        raise ValueError("Incomplete trial results")
    return seen


def inventory(folder, rev):
    plan = json.loads((folder / "plan.json").read_text(encoding="utf8"))
    data = (folder / "cards.jsonl").read_bytes()
    if (not plan["tests_run"] or plan["engine"] != rev or plan["inventory_sha256"] != digest(data)
            or plan["missing_cases"] or plan["missing_mechanic_cases"] or plan["lost_cases"]):
        raise ValueError(f"Expected verified inventory in {folder}")
    return list(map(json.loads, data.splitlines()))


def compare(cards, current, results):
    before = {c["name"]: c for c in cards}
    for c in current:
        name = c["name"]
        if c["status"] != "active" or before[name]["status"] == "active":
            continue
        outcome = results.get(name, "outside_probe")
        if not c["cases"] or (name in results and (
                c["script_sha256"] != before[name]["script_sha256"] or outcome != "cast_only")):
            raise ValueError(f"Review activation of {name}: {outcome}")
        yield dict(name=name, zh=c["zh"], trial=outcome, cases=c["cases"],
                   printings=sum(v == "active" for v in c["prints"].values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("root", "baseline", "exe", "out"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--verified", type=Path, help="Compare with a separate verified migration plan")
    args = parser.parse_args()
    rev, scripts, tokens, *_ = load_sources(args.root)
    cards = inventory(args.baseline, rev)
    batch = trials(cards, scripts)
    output = subprocess.run([args.exe], input=encode([list(batch.values()), tokens]).encode(),
                            stdout=subprocess.PIPE, check=True, timeout=240)
    results = classify(batch, map(json.loads, output.stdout.decode().splitlines()))
    groups = Counter()
    args.out.mkdir(parents=True, exist_ok=True)
    with (args.out / "trials.jsonl").open("w", encoding="utf8") as f:
        for c in cards:
            name = c["name"]
            if name not in results:
                continue
            effect = "+".join(t for t in c["features"] if t.startswith(("A:", "T:", "SVar:"))) or "+".join(
                t for t in c["features"] if t.startswith("K:")) or "other"
            groups[effect, results[name]] += 1
            f.write(encode(dict(name=name, zh=c["zh"], script_sha256=c["script_sha256"],
                                result=results[name], family=effect, features=c["features"])) + "\n")
    with (args.out / "families.tsv").open("w", encoding="utf8") as f:
        f.write("family\tresult\tcount\n")
        for (family, result), count in groups.most_common():
            f.write(f"{family}\t{result}\t{count}\n")
    report = dict(engine=rev, trials=len(batch), outcomes=Counter(results.values()))
    if args.verified:
        added = list(compare(cards, inventory(args.verified, rev), results))
        report["verified_new_names"] = len(added)
        report["verified_trials"] = Counter(c["trial"] for c in added)
        (args.out / "verified.jsonl").write_text("".join(encode(c) + "\n" for c in added), encoding="utf8")
    summary = encode(report)
    (args.out / "summary.json").write_text(summary + "\n", encoding="utf8")
    print(summary)
    if "panic" in results.values():
        raise SystemExit("SA panicked, inspect trials.jsonl")


if __name__ == "__main__":
    main()
