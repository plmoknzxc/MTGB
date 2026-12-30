"""Seeded self-play and automatic replay against the Rust ai_stress example."""
import argparse
import csv
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import gzip
import hashlib
import itertools
import json
import os
from pathlib import Path
import random
import subprocess
import sys
import time


def load_deck(path):
    fmt = None
    result = {"cards": [], "sideboard": []}
    items = None
    for line in path.read_text(encoding='utf-8-sig').splitlines():
        line = line.strip()
        if line.startswith("#format "):
            fmt = line.split()[1]
        elif line in ("#main", "!side"):
            items = result["cards" if line == "#main" else "sideboard"]
        elif line.startswith(("#", "!")):
            if items is not None:
                raise ValueError((path.name, line))
        elif line and items is not None:
            count, key = line.split()
            code, num = key.split("/", 1)
            items.append(dict(setCode=code, collectorNumber=num, count=int(count)))
    if not fmt or sum(x["count"] for x in result["cards"]) < 60:
        raise ValueError(path)
    return fmt, result


def constructed(folder, seed, rounds):
    groups = defaultdict(list)
    for path in sorted(folder.glob("*.mdk")):
        fmt, deck = load_deck(path)
        groups[fmt].append(deck)
    if not groups:
        raise ValueError(f"no .mdk in {folder}")
    for fmt, decks in sorted(groups.items()):
        rng = random.Random(f"constructed:{seed}:{fmt}")
        pairs = list(itertools.permutations(decks,2)) or [(decks[0],decks[0])]
        for i in range(rounds):
            if i % len(pairs) == 0:
                rng.shuffle(pairs)
            yield fmt, dict(formatId=fmt, aiSeat=2, session='selfplay', firstPlayerSeat=rng.randint(1,2),
                            startingLife=20, seed=rng.randrange(1,2**31), decks=pairs[i%len(pairs)])


def protocol_failures(folder):
    path = folder / "protocol/results.json" if folder else None
    if not path or not path.is_file():
        return set()
    return {key for key, row in json.loads(path.read_bytes()).items() if row["status"] != "ended"}


def protocol_cases(todo, problems, rounds, previous):
    """Sample every format and always include observed failures, even after repair."""
    required = protocol_failures(previous)
    required.update(r["key"] for r in problems)
    seen = Counter()
    for key, mode, _ in todo:
        seen[mode] += 1
        if seen[mode] <= rounds or key in required:
            yield key
        elif previous:
            old = json.loads((previous/key/"result.json").read_bytes())
            if old["status"] != "ended" or old.get("menu_error"):
                yield key


def inputs(args):
    if args.replay:
        failed = protocol_failures(args.replay) if args.protocol_rounds else set()
        for path in sorted(args.replay.glob("*/result.json")):
            record = json.loads(path.read_bytes())
            if args.mode and record["mode"] not in args.mode:
                continue
            if args.all or record["status"] != "ended" or record.get("menu_error") or path.parent.name in failed:
                yield path.parent.name, record["mode"], json.loads(path.with_name("start.json").read_bytes())
        return
    batches = []
    if args.decks:
        batches.append(constructed(args.decks,args.seed,args.rounds))
    if args.multi:
        import stress_multiplayer
        batches.append(stress_multiplayer.cases(args.seed,args.rounds))
    if args.limited:
        import stress_limited
        batches.append(stress_limited.cases(args.seed,args.rounds))
    counts = Counter()
    for batch in batches:
        for mode, start in batch:
            if args.mode and mode not in args.mode:
                continue
            counts[mode] += 1
            yield f"{mode}-{counts[mode]:04d}",mode,start


def stamp(record):
    return [record.get(k) for k in ("status","error","stage","turn","phase","step","seat","menu_error","winners","traceHash")]


def run_one(args, item):
    key, mode, start = item
    path = args.output / key
    path.mkdir(exist_ok=False)
    cfg = path/'start.json'
    cfg.write_text(json.dumps(start,ensure_ascii=False),encoding='utf8')

    def play(tag):
        t = time.monotonic()
        with (path/(tag+'.trace')).open('wb') as trace:
            try:
                p = subprocess.run([args.exe,cfg],env=dict(os.environ,SA_STRESS_TRACE='1'),stdout=subprocess.PIPE,
                                   stderr=trace,timeout=args.timeout)
                if p.stdout:
                    try:
                        res = json.loads(p.stdout)
                    except (ValueError, UnicodeError):
                        res = dict(status="crash",error=f"malformed result (exit {p.returncode})")
                else:
                    res = dict(status="crash",error=str(p.returncode))
                if p.returncode != 0 and res.get('status') == 'ended' and not res.get('menu_error'):
                    res.update(status='crash',error=str(p.returncode))
            except subprocess.TimeoutExpired:
                res=dict(status='timeout',error='wall time limit')
        tmp=path/(tag+'.trace')
        data=tmp.read_bytes()
        with gzip.open(path/(tag+'.trace.gz'),'wb',compresslevel=2) as archive:
            archive.write(data)
        tmp.unlink()
        actions=[l for l in data.splitlines() if l[:1].isdigit()]
        res.update(mode=mode,key=key,seed=start["seed"],seats=len(start["decks"]),seconds=round(time.monotonic()-t,3),
                   traceHash=hashlib.sha256(b'\n'.join(actions)).hexdigest(),actions=len(actions))
        if res.get("status")=="ended" and not res.get("actions"):
            res.update(status="bad-trace",error="no actions")
        if res.get("status")=="ended" and any(not 1<=n<=res["seats"] for n in res['winners']):
            res.update(status='invalid-winner')
        return res
    def save(key,data):
        (path/(key+'.json')).write_text(json.dumps(data,ensure_ascii=False,indent=1),encoding='utf8')
    res=play('first')
    save('result',res)
    if res['status']!='ended' or res.get('menu_error'):
        print('CHECK',key,res.get('turn'),res.get('error') or str(res.get('menu_error'))[:145],flush=True)
        repeated=play('replay')
        save('replay',repeated)
        res['reproduced']=stamp(repeated)==stamp(res)
        save('result',res)
    if args.replay:
        old=args.replay/key
        with gzip.open(old/'first.trace.gz','rb') as a,gzip.open(path/'first.trace.gz','rb') as b:
            equal=0
            for l,r in zip(a,b):
                if l!=r or not l[:1].isdigit(): break
                equal+=1
        res['commonPrefix']=equal
        res['previousActions']=json.loads((old/'result.json').read_bytes())["actions"]
        save('result',res)
    return res


def combination_report(rows, catalog, folder):
    """Count exact seat pairs, not just matching totals in each family.

    Card names are roles named by the fixture. A card can be a target, cost,
    observer or countered spell. None implies full validation of that script.
    """
    names = set(catalog)
    if not names or len(names) != len(catalog):
        raise RuntimeError("missing or duplicate script names in combo catalog")
    pairs = {}
    counts, outcomes = Counter(), Counter()
    hand = Counter()
    inspected = {2: set(), 4: set()}
    passed, failed = defaultdict(Counter), Counter()
    for row in rows:
        seats, family = row["seats"], row["family"]
        prefix, sep, suffix = row["key"].partition("|")
        if seats not in (2, 4) or prefix != str(seats) or not sep or not suffix.startswith(family + "|"):
            raise RuntimeError(f"invalid combination identity: {row['key']}")
        if pairs.get(suffix, 0) & seats:
            raise RuntimeError(f"duplicate combination: {row['key']}")
        pairs[suffix] = pairs.get(suffix, 0) | seats
        counts[family, seats] += 1
        fields = suffix.split("|")[1:]
        roles = names.intersection(fields)
        if row["status"] == "failure":
            failed.update(roles)
            continue
        if row["status"] != "pass" or row["stage"] != "checked":
            raise RuntimeError(f"unfinished combination: {row['key']}")
        if family.startswith("hand-"):
            held = fields[1:]
            if row["inspected"] != len(held) or not names.issuperset(held):
                raise RuntimeError(f"hand fixture/catalog mismatch: {row['key']}")
            inspected[seats].update(held)
            hand["inspected"] += len(held)
            hand["discarded" if "discarded" in row else "missed"] += 1
        for name in roles:
            passed[name][family] += 1
        if "outcome" in row:
            outcomes[row["outcome"]] += 1
    missing = [k for k, v in pairs.items() if v != 6]
    if missing or not pairs:
        raise RuntimeError(f"missing two or four player combination: {missing[:4]}")

    if hand:
        hand["both_seats"] = len(inspected[2] & inspected[4])
        if not failed and hand["both_seats"] != len(names):
            raise RuntimeError("not every script was inspected in both table sizes")
    # Keep all catalog rows, including scripts not reached by any passing case.
    levels = Counter()
    with (folder / "combination-coverage.csv").open("w", encoding="utf-8-sig", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(["script", "scope", "passed", "failed", "families"])
        for name in sorted(names):
            groups = passed.get(name, {})
            if not groups:
                level = "unreached"
            elif any(not k.startswith(("hand-", "stack-")) for k in groups):
                level = "other-interactions"
            elif any(k.startswith("stack-") for k in groups):
                level = "stack-or-stack-and-hand"
            else:
                level = "hand-only"
            levels[level] += 1
            writer.writerow([name, level, sum(groups.values()), failed[name], "|".join(sorted(groups))])
    return dict(total=sum(counts.values()), pairs=len(pairs), families=len(counts)//2,
                catalog=len(names), represented=len(passed), scope=dict(levels),
                hand=dict(hand), outcomes=dict(outcomes), groups={f"{k}-{n}": count for (k,n),count in sorted(counts.items())})


def combinations(exe, folder, timeout):
    """Retain the initial failure even if an exact replay subsequently passes."""
    def run(name, *extra):
        path = folder / (name + ".jsonl")
        with path.open("wb") as out, (folder / (name + ".log")).open("wb") as err:
            proc = subprocess.run([exe, *extra], stdout=out, stderr=err, timeout=timeout)
        return path, proc.returncode

    catalog = json.loads(subprocess.check_output([exe, "--catalog"], timeout=timeout))
    path, code = run("combinations")
    failures = {}
    def record(rows):
        for line in rows:
            row = json.loads(line)
            if row["status"] == "failure":
                failures[row["key"]] = row
            yield row

    with path.open("rb") as rows:
        summary = combination_report(record(rows), catalog, folder)
    if code != int(bool(failures)):
        raise RuntimeError(f"invalid combination run, see {path.with_suffix('.log')}")
    reproduced = 0
    if failures:
        retry_path, code = run("combination-retry", "--replay-failures", path)
        seen = set()
        retry_failed = False
        with retry_path.open("rb") as rows:
            for line in rows:
                row = json.loads(line)
                key = row["key"]
                if key not in failures or key in seen or row["status"] not in ("pass","failure"):
                    raise RuntimeError(f"invalid combination retry: {key}")
                seen.add(key)
                retry_failed |= row["status"] == "failure"
                reproduced += row == failures[key]
        if seen != failures.keys() or code != int(retry_failed):
            raise RuntimeError("combination retry set changed or replay crashed")
    return dict(**summary, failed=len(failures), reproduced=reproduced,
                engine=hashlib.sha256(exe.read_bytes()).hexdigest())


def random_boards(args):
    import interaction_lab
    out = args.output / "boards"
    code = interaction_lab.run(argparse.Namespace(
        exe=args.combos, output=out, seed=args.seed, jobs=args.jobs,
        count=args.boards_per_family, timeout=args.timeout, family=None, replay=None))
    result = json.loads((out / "summary.json").read_bytes())
    if code != int(bool(result["failures"])):
        raise RuntimeError("inconsistent board report")
    return result


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--exe",type=Path)
    ap.add_argument("--output",required=True,type=Path)
    ap.add_argument("--seed",type=int,default=734193)
    ap.add_argument("--rounds",type=int,default=20)
    ap.add_argument("--decks",type=Path)
    ap.add_argument("--limited",action='store_true')
    ap.add_argument("--multi",action='store_true')
    ap.add_argument("--combo-timeout",type=float,default=1200,help="seconds per full matrix or replay")
    ap.add_argument("--boards-per-family", type=int, default=0,
                    help="with --combos, also generate this many paired boards per family")
    ap.add_argument("--combos", type=Path, help="run the combo_stress executable and replay its failures")
    ap.add_argument("--protocol-rounds", type=int, default=0, help="also drive N starts per mode through MTGB_SA_WORKER")
    ap.add_argument("--mode",action='append')
    ap.add_argument("--jobs",type=int,default=4)
    ap.add_argument("--timeout",type=float,default=180)
    ap.add_argument("--replay",type=Path)
    ap.add_argument("--all",action='store_true',help='also replay successful games')
    args=ap.parse_args()
    if args.boards_per_family < 0 or (args.boards_per_family and not args.combos):
        ap.error("positive --boards-per-family requires --combos")
    todo=list(inputs(args))
    if not todo and (not args.combos or args.replay or args.decks or args.multi or args.limited
                     or args.mode or args.protocol_rounds):
        ap.error("no games selected")
    if todo and not args.exe:
        ap.error("--exe is required for self-play")
    engine = None
    if args.exe:
        args.exe=args.exe.resolve(strict=True)
        engine=hashlib.sha256(args.exe.read_bytes()).hexdigest()
    if args.jobs < 1 or args.timeout <= 0 or args.combo_timeout <= 0 or args.protocol_rounds < 0:
        ap.error("invalid jobs, timeout or protocol rounds")
    args.output.mkdir(parents=True,exist_ok=False)
    (args.output/"manifest.json").write_text(json.dumps(dict(args=vars(args),engine=engine,
                                        cases=len(todo)),default=str,indent=1),encoding="utf8")
    summary = {}
    failed = False
    if args.combos:
        summary["combinations"] = combinations(args.combos.resolve(strict=True),args.output,args.combo_timeout)
        print({k:v for k,v in summary["combinations"].items() if k!="groups"},flush=True)
        failed = bool(summary["combinations"]["failed"])
        if args.boards_per_family:
            summary["boards"] = random_boards(args)
            if summary["boards"]["executableSHA256"] != summary["combinations"]["engine"]:
                raise RuntimeError("different executables used for fixed and generated boards")
            failed |= bool(summary["boards"]["failures"])
        if not todo:
            (args.output / "summary.json").write_text(json.dumps(summary,indent=2),encoding="utf8")
            return int(failed)
    print(len(todo),'games',flush=True)
    with ThreadPoolExecutor(args.jobs) as pool:
        results=list(pool.map(lambda c:run_one(args,c),todo))
    problems=[r for r in results if r['status']!='ended' or r.get('menu_error')]
    summary["games"] = dict(total=len(results), failed=len(problems),
                            reproduced=sum(r["reproduced"] for r in problems),
                            modes=dict(Counter(r["mode"] for r in results)))
    print(summary["games"],flush=True)
    failed |= bool(problems)
    if args.protocol_rounds:
        out = args.output / "protocol"
        subset = list(protocol_cases(todo, problems, args.protocol_rounds, args.replay))
        p = subprocess.run([sys.executable,"-B","-X","utf8",Path(__file__).with_name("stress_protocol.py"),
                            "--inputs",args.output,"--output",out,"--only",*subset])
        protocol = json.loads((out / "results.json").read_bytes())
        summary["protocol"] = dict(total=len(protocol),failed=sum(g["status"]!="ended" for g in protocol.values()))
        failed |= p.returncode != 0 or set(protocol) != set(subset) or summary["protocol"]["failed"] > 0
    (args.output / "summary.json").write_text(json.dumps(summary,indent=2),encoding="utf8")
    return int(failed)


if __name__=='__main__':
    raise SystemExit(main())
