"""Cast from real prerequisites into randomized observers at two seat counts.

The observer's resolution is independently checked before the spell can change
the battlefield. This is not an oracle for the entire text of the focus card.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess

import four_seats
import hand_fixtures
from hand_sweep import emit, sha
from interaction_lab import encode

HERE = Path(__file__).resolve().parent
LAND = ("Territorial Scythecat", "Vinelasher Kudzu", "Prowling Felidar")
CAST = ("Managorger Hydra", "Sunscorch Regent")
SIZES = (2, 4)


def prerequisite(row):
    row = hand_fixtures.refine(row)
    # The previous sweep did not have these spells in its frozen roster.
    name = row["name"]
    if name in {"Blade Banish", "Reprisal", "Pillar of Light", "Pierce the Sky", "Sungold Barrage",
                "Leaf Arrow", "Collar the Culprit", "Icehide Golem"}:
        row = dict(row, fixture={"players": [
            {"hand": [name, "Island"], "life": 40, "library": ["Forest"] * 20,
             "battlefield": ["Snow-Covered Forest", "Island", "Mountain"]},
            {"hand": ["Island"], "life": 40, "battlefield": ["Serra Angel", "Forest"],
             "library": ["Island"] * 20}]})
    if name in {"Deny Existence", "False Summoning", "Essence Scatter", "Preemptive Strike", "Remove Soul"}:
        row = dict(row, stack_subject="Runeclaw Bear")
    if name in {"Counterspell", "Negate", "Cancel", "Dissipate"}:
        row = dict(row, stack_subject="Shock")
    return row


def make_key(spec):
    return hashlib.sha256(encode(spec).encode()).hexdigest()


def generate(base, scripts, seed):
    names = sorted(scripts)
    if set(names) != set(base):
        raise ValueError("missing or extra prerequisites")
    random.Random(seed).shuffle(names)
    for name in names:
        rng = random.Random(f"{seed}/{name}")
        face = scripts[name]
        land = "Land" in next(line[6:].split() for line in face.splitlines() if line.startswith("Types:"))
        group = LAND if land else CAST
        observers = [[card, rng.randrange(3)]
                     for card in rng.sample(group, rng.randint(1, len(group)))]
        suspend = "ManaCost:no cost" in face.splitlines() and "\nK:Suspend:" in face
        spec = dict(prerequisite(base[name]), watch=observers, branch=rng.getrandbits(32),
                    want="land" if land else "suspend" if suspend else "cast")
        yield dict(spec, key=make_key(spec))


def paired(specs):
    rows, names = [], set()
    for spec in specs:
        name = spec["name"]
        body = {k: v for k, v in spec.items() if k != "key"}
        watch = spec["watch"]
        if (not watch or len(watch) > 3 or len({n for n, _ in watch}) != len(watch)
                or any(not n or offset not in range(3) for n, offset in watch)
                or "seats" in spec or spec["key"] != make_key(body) or name in names):
            raise ValueError("invalid or duplicate cast plan: " + name)
        names.add(name)
        rows.extend(dict(spec, seats=n) for n in SIZES)
    if not rows:
        raise ValueError("no casts")
    return rows


def check(spec, row):
    if any(row.get(k) != spec[k] for k in ("key", "name", "seats")):
        raise ValueError("mismatched cast result")
    if row.get("stage") != "checked" or "panic" in row or "error" in row:
        return False
    size = spec["seats"]
    if (row["action"] != spec["want"] or not row["source"].startswith("card:")
            or row["variants"] <= 0 or row["choice"] != spec["branch"] % row["variants"]
            or row["before"]["terminal"] or row["steps"] < 0
            or (row["after"]["stack"] and not row["after"]["terminal"])
            or any(len(row[s][key]) != size for s in ("before", "after")
                   for key in ("life", "library", "hand", "graveyard"))):
        raise ValueError("invalid cast receipt: " + spec["name"])
    values = row["counts"]
    if len(values) != len(spec["watch"]) or not values:
        raise ValueError("incomplete observer identities")
    paid = row.get("paidLastLife", False)
    if paid and (spec["name"] not in {"Necrologia", "Hatred", "Toxic Deluge", "Bond of Agony",
                                      "Fire Covenant", "Fix What's Broken", "Vicious Rivalry"}
                 or row["after"]["life"][size-2] != 0):
        raise ValueError("wrong caster for final life payment")
    if paid and size == 2:
        return row["after"]["terminal"] and not any(values)
    return all(v == 1 or (v == 2 and spec["name"] == "Consign to Memory") for v in values)


def batch(exe, rows, directory, timeout):
    directory.mkdir()
    plan = directory / "input.jsonl"
    report = directory / "result.jsonl"
    emit(plan, rows)
    env = dict(os.environ, MTGB_CAST_PLAN=str(plan), MTGB_CAST_REPORT=str(report),
               RUST_MIN_STACK="67108864")
    with (directory / "run.log").open("wb") as log:
        try:
            code = subprocess.run([exe, "--exact", "four_seats::random_cast::run", "--nocapture"],
                                  cwd=HERE, env=env, stdout=log, stderr=subprocess.STDOUT,
                                  timeout=timeout, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).returncode
        except subprocess.TimeoutExpired:
            code = "timeout"
    lines = report.read_bytes().splitlines(keepends=True) if report.exists() else []
    if lines and code and not lines[-1].endswith(b"\n"):
        lines.pop()
    if len(lines) > len(rows):
        raise RuntimeError("extra cast results")
    results = [json.loads(line) for line in lines]
    for spec, result in zip(rows, results):
        check(spec, result)
    if len(results) == len(rows):
        # Python can reject an otherwise successful Rust receipt independently.
        if code != (101 if any(r["stage"] != "checked" for r in results) else 0):
            raise RuntimeError(f"unexpected test exit {code} at {directory}")
    elif not code:
        raise RuntimeError("incomplete cast execution")
    else:
        # A worker crash must not credit or suppress the remainder of the shard.
        bad = rows[len(results)]
        results.append(dict(name=bad["name"], seats=bad["seats"], key=bad["key"],
                            stage="worker", error=str(code)))
        if len(results) < len(rows):
            # The first board may itself have crashed the process. Try the
            # suffix, but don't spawn hundreds of processes on startup failure.
            rest = rows[len(results):]
            if not lines and directory.name == "rest":
                raise RuntimeError(f"repeated failure before first receipt at {directory}")
            results.extend(batch(exe, rest, directory / "rest", timeout))
    return results


def run_group(args, folder, rows):
    folder.mkdir()
    chunks = list(enumerate(rows[i:i+1200] for i in range(0, len(rows), 1200)))
    def work(item):
        index, items = item
        return batch(args.exe, items, folder / str(index), args.timeout)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        results = [row for group in pool.map(work, chunks) for row in group]
    if len(rows) != len(results):
        raise RuntimeError("missing cast results")
    return results


def fail_key(r):
    return [r.get(k) for k in ("name", "seats", "stage", "error", "panic", "action", "variants", "choice")]


def reproduce(args, out, failed):
    # Reproduce every failed size. Keep the original, then try every smaller
    # nonempty subset of the at most three observers, in increasing size.
    from itertools import combinations
    attempts = run_group(args, out/"repeat", [s for s, _ in failed])
    reproduced, trials = {}, []
    for (spec, first), retry in zip(failed, attempts):
        if first != retry:
            continue
        identity = spec["key"], spec["seats"]
        reproduced[identity] = spec, first
        for n in range(1, len(spec["watch"])):
            for watches in combinations(spec["watch"], n):
                candidate = dict(spec, watch=list(watches))
                candidate["key"] = make_key({k: v for k, v in candidate.items() if k not in ("key", "seats")})
                trials.append((identity, candidate))
    if trials:
        tested = run_group(args, out/"trials", [t for _, t in trials])
        for (identity, candidate), result in zip(trials, tested):
            best, prior = reproduced[identity]
            if (len(candidate["watch"]) < len(best["watch"])
                    and not check(candidate, result) and fail_key(result) == fail_key(prior)):
                reproduced[identity] = candidate, result
    confirmed = 0
    if reproduced:
        confirm = run_group(args, out/"confirm", [s for s, _ in reproduced.values()])
        emit(out/"minimized.jsonl", (dict(original=key, spec=spec, result=row, confirmed=again == row)
              for (key, (spec, row)), again in zip(reproduced.items(), confirm)))
        confirmed = sum(row == again for (_, row), again in zip(reproduced.values(), confirm))
    return len(reproduced), confirmed


def run(args):
    out = args.output.resolve()
    out.mkdir(parents=True)
    args.exe = args.exe.resolve(strict=True)
    binary = sha(args.exe)
    raw = subprocess.check_output([args.catalog.resolve(strict=True), "--lab-catalog"], timeout=args.timeout)
    scripts = {}
    for line in raw.splitlines():
        n, _, s = json.loads(line)
        if n in scripts or not n or not s:
            raise ValueError("bad catalog entry")
        scripts[n] = s
    if args.replay:
        specs = [json.loads(line) for line in args.replay.read_bytes().splitlines()]
        if not all(s["name"] in scripts for s in specs):
            raise ValueError("replay outside current pool")
    else:
        base = four_seats.prepare(HERE, out, {}, scripts, set(scripts), set(scripts))
        specs = list(generate(base, scripts, args.seed))
    rows = paired(specs)
    emit(out/"plan.jsonl", specs)
    results = run_group(args, out/"first", rows)
    emit(out/"results.jsonl", results)
    failed = [(spec, row) for spec, row in zip(rows, results) if not check(spec, row)]
    names = {spec["name"] for spec, _ in failed}
    emit(out/"failures.jsonl", [spec for spec in specs if spec["name"] in names])
    repeated, confirmed = reproduce(args, out, failed) if failed else (0, 0)
    if sha(args.exe) != binary:
        raise ValueError("binary changed")
    summary = dict(testSHA256=binary, catalogSHA256=hashlib.sha256(raw).hexdigest(),
                   planSHA256=sha(out/"plan.jsonl"), resultsSHA256=sha(out/"results.jsonl"),
                   seed=None if args.replay else args.seed, scripts=len(scripts), names=len(specs),
                   paired=len(specs)-len(names), tests=len(rows), failed=len(failed), reproduced=repeated, confirmed=confirmed,
                   outcomes=Counter(f"{r['seats']}/{r.get('action')}/{r['stage']}" for r in results))
    print(encode(summary))
    (out/"summary.json").write_text(json.dumps(summary,indent=2),encoding="utf8")
    return int(bool(failed))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--exe", type=Path, required=True, help="Rust test binary built from mtgb-sa")
    p.add_argument("--catalog", type=Path, required=True, help="matching combo_stress example")
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--seed", type=int, default=2064801)
    p.add_argument("--replay", type=Path, help="plan.jsonl or failures.jsonl")
    p.add_argument("--timeout", type=int, default=360)
    p.add_argument("--jobs", type=int, default=4)
    args = p.parse_args()
    if min(args.jobs,args.timeout) < 1:
        p.error("invalid limits")
    raise SystemExit(run(args))
