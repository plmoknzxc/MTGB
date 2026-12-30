"""Run action_probe against pinned candidates. Never an admission test.

Build the release example under the same catalog environment as the worker.
Pass --engine <pinned checkout> --probe <example exe> --input <candidate CSV>
--out <report path>. Print slots are zero-based within the script, including
mana abilities. A resolved action proves neither the effect nor its UI.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import subprocess

from catalog import load_sources
from zone_corrections import corrected


def prepare(rows, scripts):
    items = []
    unique = set()
    for row in rows:
        name = row["英文名"]
        if not name or name in unique:
            raise ValueError("Duplicate or empty name " + name)
        unique.add(name)
        matches = [s for s in scripts[name]
                   if hashlib.sha256(s.encode()).hexdigest() == row["脚本指纹"]]
        if len(matches) != 1:
            raise ValueError("Missing, stale or ambiguous source " + name)
        script = matches[0]
        count = sum(line.startswith("A:AB$") for line in script.splitlines())
        items.append((name, corrected(name, script), count))
    if not items:
        raise ValueError("Empty candidate list")
    return items


def parse(items, raw, zones=False):
    expected = {(i, slot) for i, (_, _, n) in enumerate(items)
                for slot in ["cast", *map(str, range(n))]}
    if zones:
        expected = {(i, "zone" + str(k)) for i, (_, script, _) in enumerate(items)
                    for k in range(sum(s.startswith("T:Mode$ ChangesZone") for s in script.splitlines()))}
    results = {name: {} for name, _, _ in items}
    for line in raw.splitlines():
        i, slot, result = line.split()
        key = int(i), slot
        if key not in expected or result not in ("resolved", "review"):
            raise ValueError("Unexpected or duplicate result " + line)
        expected.remove(key)
        results[items[int(i)][0]][slot] = result
    if expected:
        raise ValueError(f"Missing {len(expected)} actions")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("engine", "probe", "input", "out"):
        parser.add_argument("--" + flag, required=True, type=Path)
    parser.add_argument("--zones", action="store_true", help="Exercise zone triggers separately")
    args = parser.parse_args()
    rev, scripts, tokens, *_ = load_sources(args.engine)
    with args.input.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    items = prepare(rows, scripts)
    data = json.dumps([items, tokens], ensure_ascii=False).encode()
    cmd = [str(args.probe.resolve(strict=True))] + (["--zones"] if args.zones else [])
    proc = subprocess.run(cmd, input=data,
                          stdout=subprocess.PIPE, check=True)
    results = parse(items, proc.stdout.decode(), args.zones)
    report = dict(runtime={n: hashlib.sha256(s.encode()).hexdigest() for n, s, _ in items},
                  engine=rev, probe_sha256=hashlib.sha256(args.probe.read_bytes()).hexdigest(),
                  scripts={r["英文名"]: r["脚本指纹"] for r in rows}, actions=results)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    failures = sum(v == "review" for modes in results.values() for v in modes.values())
    print(len(items), "cards", sum(len(modes) for modes in results.values()), "actions", failures, "review")
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
