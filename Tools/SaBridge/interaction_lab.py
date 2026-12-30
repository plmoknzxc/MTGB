"""Generate paired SA boards, compare outcomes, replay and reduce discrepancies."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib
import json
import os
from pathlib import Path
from random import Random
import subprocess

import lab_coverage

FAMILIES = ("combat", "chain", "stack", "arena", "insight")
SEATS = (2, 4)


def encode(record):
    return json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                      allow_nan=False)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write_rows(path, rows):
    with path.open("x", encoding="utf8", newline="\n") as fp:
        for row in rows:
            print(encode(row), file=fp)


def request(spec, seats):
    key = digest(encode(spec).encode())
    return dict(key=key, seats=seats, spec=spec)


def generate(args, scripts):
    if args.replay:
        # Re-run both sizes even when only one seat count failed.
        seen = set()
        with args.replay.open(encoding="utf8") as source:
            for line in source:
                record = json.loads(line)
                spec = record["spec"]
                key = request(spec, 2)["key"]
                if record["key"] != key:
                    raise ValueError("replay spec changed")
                if key not in seen:
                    seen.add(key)
                    yield spec
        return
    for family in args.family or FAMILIES:
        rng = Random(f"{args.seed}/{family}")
        cases = importlib.import_module("lab_" + family).plans(rng, args.count, scripts)
        for spec in cases:
            if spec["family"] != family:
                raise ValueError("generator returned a different family")
            yield spec


def plan(specs, scripts):
    cases = {}
    for spec in specs:
        cards = spec["cards"]
        extras = spec["extras"]
        if (spec["family"] not in FAMILIES or not isinstance(cards, list) or len(cards) < 2
                or not isinstance(extras, list) or not isinstance(spec["params"], dict)
                or any(n not in scripts for n in cards + extras)):
            raise ValueError(f"bad board: {spec}")
        for seats in SEATS:
            cmd = request(spec, seats)
            k = (cmd["key"], seats)
            if k in cases:
                raise ValueError(f"duplicate board: {spec}")
            cases[k] = cmd
    if not cases:
        raise ValueError("no scenarios to test")
    return cases


def difference(a, b):
    """Stable first violated property, independent of unrelated optional cards."""
    if type(a) is not type(b):
        return ["type", type(a).__name__, type(b).__name__]
    if isinstance(a, dict):
        if a.keys() != b.keys():
            return ["fields", sorted(a.keys() ^ b.keys())]
        for key in sorted(a):
            delta = difference(a[key], b[key])
            if delta:
                return [key, *delta]
    elif isinstance(a, list):
        if len(a) != len(b):
            return ["length", len(b) > len(a)]
        for i, (left, right) in enumerate(zip(a, b)):
            delta = difference(left, right)
            if delta:
                # A stack trace is keyed by the resolving card, not the depth.
                index = (left[0] if isinstance(left, list) and left
                         and isinstance(left[0], str) else i)
                return [index, *delta]
    elif a != b:
        return ["more" if b > a else "less"] if type(a) in (float, int) else ["value", a, b]
    return []


def signature(row):
    status = row["status"]
    if status == "pass":
        return None
    if status == "mismatch":
        context = difference(row["expected"], row["actual"])
    elif status == "panic":
        context = [row["site"], row["error"].splitlines()[0]]
    else:
        context = [row["error"]]
    spec = row["spec"]
    return [row["family"], row["seats"], spec["cards"], spec["params"],
            status, row["stage"], context]


def complete(cmd, row):
    """Do not count two equal partial snapshots as a successful interaction."""
    paths, outcome = row["paths"], row["expected"]
    cards, extras = cmd["spec"]["cards"], cmd["spec"]["extras"]
    n, seats = len(cards) + len(extras), cmd["seats"]
    if not paths or not all(isinstance(path, list) and path and
                            all(isinstance(key, str) and key for key in path)
                            for path in paths):
        return False
    if row["family"] in ("arena", "insight"):
        return importlib.import_module("lab_" + row["family"]).complete(cmd, row)
    if row["family"] == "stack":
        return (row["stage"] == "stack trajectory" and len(paths) == n-1
                and isinstance(outcome, list) and len(outcome) >= 2
                and outcome[0][0] == (cards + extras)[-1]
                and all(len(step) == 3 and step[1] and len(step[2]) == seats
                        for step in outcome[:-1])
                and len(outcome[-1]) == 2 and outcome[-1][0] == "cleanup" and bool(outcome[-1][1]))
    if not isinstance(outcome, dict):
        return False
    if row["family"] == "combat":
        return (row["stage"] == "combat outcome" and "blocks" in outcome
                and len(outcome.get("objects", [])) == n and len(outcome.get("life", [])) == seats
                and sum(p[0].startswith("attack:") for p in paths) == (n+1)//2
                and ["ok"] in paths)
    return (row["family"] == "chain" and row["stage"] == "verify " + cards[2]
            and len(paths) == 3 and len(paths[1]) >= 2 and outcome.get("drawn") == 2
            and len(outcome.get("bodies", [])) >= 2 and len(outcome.get("payment", [])) == 3
            and all(len(outcome.get(k, [])) == seats for k in
                    ("entered", "sacrificed", "swept", "graveyards", "remaining")))


def receipt(cmd, row):
    """Rust assertions and the serialized predictions must agree."""
    if (row["key"] != cmd["key"] or row["seats"] != cmd["seats"]
            or row["family"] != cmd["spec"]["family"] or not row.get("stage")):
        raise ValueError("wrong board, seat or stage in result")
    if row["status"] == "panic":
        if not row.get("error") or not row.get("site"):
            raise ValueError("missing panic details")
    else:
        expected, actual = row["expected"], row["actual"]
        if not isinstance(expected, (dict, list)) or not expected:
            raise ValueError("empty prediction")
        status = "mismatch" if difference(expected, actual) else "pass"
        if row["status"] != status:
            raise ValueError("inconsistent pass flag")
        if not complete(cmd, row):
            raise ValueError("missing action or outcome evidence")
    return dict(row, spec=cmd["spec"])


def batch(exe, commands, timeout):
    """A crash must not lose the boards after it in a batch."""
    while commands:
        data = "".join(encode(cmd) + "\n" for cmd in commands).encode()
        try:
            proc = subprocess.run([exe, "--lab"], input=data, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=timeout,
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            output, code = proc.stdout, proc.returncode
        except subprocess.TimeoutExpired as e:
            output, code = e.stdout or b"", "timeout"
        # Rust explicitly flushes a complete JSON line after each case.
        lines = output.split(b"\n")
        tail = lines.pop()
        if len(lines) > len(commands):
            raise ValueError("unexpected extra receipts")
        results = [receipt(cmd, json.loads(line)) for cmd, line in zip(commands, lines)]
        yield from results
        commands = commands[len(lines):]
        if not commands:
            expected = int(any(row["status"] != "pass" for row in results))
            if code != expected or tail:
                raise RuntimeError(f"unexpected exit after final receipt: {code}")
            break
        if code in (0, 1):
            raise RuntimeError(f"incomplete batch ({code}): {proc.stderr[-500:]!r}")
        bad = commands[0]
        yield dict(**bad, family=bad["spec"]["family"], stage="worker",
                   status="timeout" if code == "timeout" else "crash", error=str(code))
        commands = commands[1:]


def reduce_board(failure, execute, log):
    """Delta-debug optional participants, then require single-deletion minimality."""
    target = signature(failure)
    if not target:
        raise ValueError("cannot shrink a passing case")
    start = failure["spec"]
    best = failure
    extras = start["extras"]
    width = len(extras)
    while width:
        for i in range(0, len(extras)-width+1):
            candidate = extras[:i] + extras[i+width:]
            spec = dict(start, extras=candidate)
            trial = execute(request(spec, failure["seats"]))
            keep = signature(trial) == target
            log(dict(trial, original=failure["key"], kept=keep))
            if keep:
                best = trial
                extras = candidate
                width = min(width, len(extras))
                break
        else:
            width //= 2
    return best


def investigate(failures, execute, out):
    # Never turn a failing first run into a pass, even if the fault is intermittent.
    minimized = []
    copies = {}
    with (out / "replay.jsonl").open("x", encoding="utf8") as replays, \
            (out / "reduction.jsonl").open("x", encoding="utf8") as trials:
        for failure in failures:
            replay = execute(request(failure["spec"], failure["seats"]))
            identical = encode(failure) == encode(replay)
            print(encode(dict(replay, reproduced=identical)), file=replays, flush=True)
            if not identical:
                continue
            sig = encode(signature(failure))
            copies[sig] = copies.get(sig, 0) + 1
            # Similar symptoms can have different causes. Minimize each original.
            best = reduce_board(failure, execute,
                                lambda x: print(encode(x), file=trials, flush=True))
            confirm = execute(request(best["spec"], best["seats"]))
            print(encode(dict(confirm, original=failure["key"], confirmation=True)),
                  file=trials, flush=True)
            minimized.append(dict(best, original=failure["key"],
                                  confirmed=encode(best) == encode(confirm)))
    write_rows(out / "minimized.jsonl", minimized)
    return dict(reproduced=sum(copies.values()), signatures=len(copies),
                confirmed=sum(r["confirmed"] for r in minimized))


def run(args):
    exe = args.exe.resolve(strict=True)
    out = args.output
    out.mkdir(parents=True, exist_ok=False)
    identity = digest(exe.read_bytes())
    raw = subprocess.check_output([exe, "--lab-catalog"], timeout=args.timeout)
    scripts, translations = {}, {}
    for line in raw.splitlines():
        name, zh, text = json.loads(line)
        if not name or name in scripts or not text:
            raise ValueError(f"invalid catalog entry {name}")
        scripts[name], translations[name] = text, zh
    cases = plan(generate(args, scripts), scripts)
    if not args.replay and len(cases) != args.count * len(args.family or FAMILIES) * len(SEATS):
        raise ValueError("incomplete generated batch")
    write_rows(out / "plan.jsonl", cases.values())
    meta = dict(seed=args.seed if not args.replay else None, executableSHA256=identity,
                catalogSHA256=digest(raw), planSHA256=digest((out/"plan.jsonl").read_bytes()),
                scenarios=len(cases)//2, replay=str(args.replay) if args.replay else None)
    (out/"manifest.json").write_text(encode(meta), encoding="utf8")
    commands = list(cases.values())
    chunks = [commands[i:i+256] for i in range(0, len(commands), 256)]
    def play(chunk):
        return list(batch(exe, chunk, args.timeout))
    def single(cmd):
        result, = play([cmd])
        return result
    results = {}
    with ThreadPoolExecutor(max_workers=args.jobs) as workers, \
            (out/"results.jsonl").open("x", encoding="utf8") as fp:
        for group in workers.map(play, chunks):
            for row in group:
                k = (row["key"], row["seats"])
                if k in results or k not in cases:
                    raise ValueError("duplicate or foreign result")
                results[k] = row
                print(encode(row), file=fp)
            fp.flush()
    if results.keys() != cases.keys():
        raise ValueError("incomplete paired results")
    failures = [r for r in results.values() if r["status"] != "pass"]
    write_rows(out/"failures.jsonl", failures)
    print(len(results), "tested,", len(failures), "failed", flush=True)
    debugging = investigate(failures, single, out)
    coverage = lab_coverage.report(out, scripts, translations, results)
    if digest(exe.read_bytes()) != identity:
        raise ValueError("executable changed during run")
    summary = dict(**meta, **coverage, **debugging, tested=len(results), failures=len(failures),
                   resultsSHA256=digest((out/"results.jsonl").read_bytes()),
                   counts=Counter(f'{r["family"]}/{r["seats"]}/{r["status"]}' for r in results.values()))
    text = json.dumps(summary, ensure_ascii=False, indent=2)
    (out/"summary.json").write_text(text+"\n", encoding="utf8")
    print(text)
    return int(bool(failures))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--exe", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--seed", type=int, default=20647)
    p.add_argument("--count", type=int, default=1200, help="boards per family")
    p.add_argument("--family", choices=FAMILIES, action="append")
    p.add_argument("--replay", type=Path, help="paired plan, failures or minimized JSONL")
    p.add_argument("--timeout", type=int, default=120, help="seconds per batch or individual replay")
    p.add_argument("--jobs", type=int, default=2)
    args = p.parse_args()
    if min(args.timeout, args.jobs, args.count) < 1 or (args.replay and args.family):
        p.error("invalid limits or filters")
    raise SystemExit(run(args))
