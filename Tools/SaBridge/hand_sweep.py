"""Reproduce the remaining hand-only coverage gap in both real SA seat counts.

Each receipt requires the bridge menu and an independently submitted action to
resolve. A failed first pass remains a failure even when a fresh process passes.
"""
import argparse
import csv
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

import four_seats
import hand_fixtures
import hand_extra

SA = Path(__file__).resolve().parent
ROSTER = SA / "data/hand-sweep.json"
EFFECTS = SA / "data/hand-effects.json"
SIZES = (2, 4)


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def emit(path, rows):
    with path.open("x", encoding="utf8", newline="\n") as f:
        for row in rows:
            print(json.dumps(row, ensure_ascii=False, separators=(",", ":")), file=f)


def roster():
    names = json.loads(ROSTER.read_text(encoding="utf8"))
    digest = hashlib.sha256("\n".join(names).encode()).hexdigest()
    if len(names) != 12787 or names != sorted(set(names)) or digest != "7ffc8c1ddb5a01ab111cf2bf8ec8d3418c8575f37ec26bd6bb8dfb01865b0ccf":
        raise ValueError("The frozen hand-only backlog has changed")
    return names


def indexed_scripts(path, wanted):
    pair = re.compile(r'\bname: ("(?:[^"\\]|\\.)*"), zh: "(?:[^"\\]|\\.)*", script: ("(?:[^"\\]|\\.)*")')
    scripts = {}
    with path.open(encoding="utf8") as f:
        for line in f:
            for raw_name, raw_script in pair.findall(line):
                name = json.loads(raw_name)
                if name in wanted:
                    if name in scripts:
                        raise ValueError("duplicate script " + name)
                    scripts[name] = json.loads(raw_script)
    missing = set(wanted) - scripts.keys()
    if missing:
        raise ValueError(f"missing {len(missing)} cards in {path}: {sorted(missing)[:5]}")
    return scripts


def prepare(out, cards, requested):
    names = set(roster())
    if requested:
        missing = set(requested) - names
        if missing:
            raise ValueError(f"outside the backlog: {sorted(missing)[:5]}")
        names = set(requested)
    scripts = indexed_scripts(cards, names)
    plan = four_seats.prepare(SA, out, {}, scripts, names, names)
    if set(plan) != names:
        raise ValueError("incomplete starting positions")
    # A hand-edited or alternate play fixture must not erase provenance.
    extra = sorted(n for n, row in plan.items() if "source" not in row)
    expected = set(json.loads(EFFECTS.read_text(encoding="utf8")))
    if len(expected) != 1198 or (expected & names) - set(extra):
        raise ValueError("supplemental checks changed or lost their original identity")
    extra_names = set(extra)
    (out / "extra.json").write_text(json.dumps(extra, ensure_ascii=False), encoding="utf8")
    return [dict(hand_fixtures.refine(r), baseline_extra=n in extra_names,
                 expect_effect=n in expected,
                 expect_suspend="ManaCost:no cost" in scripts[n].splitlines()
                 and "\nK:Suspend:" in scripts[n]) for n, r in plan.items()]


def issue(row, plan):
    for k in ("panic", "menu_error", "pending"):
        if k in row:
            return f"{k}: {row[k]}"
    size = plan["seats"]
    if row.get("seats") != size or row.get("actor") != size - 1:
        return "wrong table or actor"
    if row.get("action") != ("suspend" if plan["expect_suspend"] else "cast"):
        return "wrong front action"
    if (type(row.get("ticks")) is not int or row["ticks"] < 1
            or type(row.get("steps")) is not int or row["steps"] < 0):
        return "no menu or incomplete submission"
    mask, rest = row.get("targets"), row.get("after_exit")
    if (type(mask) is not int or not 0 <= mask < (1 << size)
            or type(row.get("menu")) is not int or row["menu"] != mask
            or type(rest) is not int or not 0 <= rest <= 14 or rest & 1
            or (rest and (size != 4 or not mask & 1))):
        return "target mask mismatch"
    for state in ("before", "after"):
        snap = row.get(state)
        if (not isinstance(snap, dict) or type(snap.get("stack")) is not int
                or type(snap.get("terminal")) is not bool
                or type(snap.get("battlefield")) is not int
                or any(not isinstance(snap.get(k), list) or len(snap[k]) != size
                       for k in ("life", "hand", "graveyard", "library"))):
            return "invalid " + state
    if row["before"]["terminal"] or (row["after"]["stack"] and not row["after"]["terminal"]):
        return "unsettled"
    if type(row.get("effect_asserted")) is not bool:
        return "missing check classification"
    if plan.get("expect_effect") and not row["effect_asserted"]:
        return "lost effect assertion"
    return None


def assess(plan, report):
    expected = {r["name"]: r for r in plan}
    if not expected or len(expected) != len(plan):
        raise ValueError("empty or duplicate plan")
    seen, faults = {}, {}
    for row in report:
        n = row["name"]
        if n not in expected or n in seen:
            raise ValueError("unexpected or duplicate receipt: " + n)
        seen[n] = row
        reason = issue(row, expected[n])
        if reason:
            faults[n] = reason
    faults.update((n, "missing receipt") for n in expected.keys() - seen.keys())
    return seen, faults


def run_once(exe, out, rows, timeout):
    out.mkdir()
    plan, report = out / "plan.jsonl", out / "report.jsonl"
    emit(plan, rows)
    env = dict(os.environ, MTGB_SA_FOUR_PLAN=str(plan), MTGB_SA_FOUR_REPORT=str(report),
               RUST_MIN_STACK="67108864")
    with (out / "run.log").open("wb") as log:
        try:
            rc = subprocess.run(
                [str(exe), "--exact", "four_seats::audit", "--test-threads=1", "--nocapture"],
                cwd=SA, env=env, timeout=timeout, stdout=log, stderr=subprocess.STDOUT,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            ).returncode
        except subprocess.TimeoutExpired:
            rc = "timeout"
    lines = report.read_bytes().splitlines(keepends=True) if report.exists() else []
    # A terminated worker may leave a torn line. Keep the file as evidence.
    if rc and lines and not lines[-1].endswith(b"\n"):
        lines.pop()
    seen, faults = assess(rows, (json.loads(line) for line in lines))
    if rc and not faults:
        faults = {r["name"]: f"suite exit {rc}" for r in rows}
    stats = {"exit": rc, "submitted": len(rows), "received": len(seen),
             "planSHA256": sha(plan), "reportSHA256": sha(report) if report.exists() else None}
    return seen, faults, stats


def paired_job(exe, out, base, count, timeout):
    plan = [dict(row, seats=count) for row in base]
    seen, errors, stats = run_once(exe, out / str(count), plan, timeout)
    passed = [r for n, r in seen.items() if n not in errors]
    stats.update(passed=len(passed), failures=len(errors),
                 casts=sum(r["action"] == "cast" for r in passed),
                 suspends=sum(r["action"] == "suspend" for r in passed),
                 playerBranches=sum(r["targets"].bit_count() for r in passed),
                 branchesAfterExit=sum(r["after_exit"].bit_count() for r in passed),
                 extraChecks=sum(r["effect_asserted"] for r in passed))
    failed = [r for r in plan if r["name"] in errors]
    replay = {}
    if failed:
        _, replay, stats["retry"] = run_once(exe, out / f"retry-{count}", failed, timeout)
        stats["sameError"] = sum(replay.get(n) == v for n, v in errors.items())
    faults = [dict(name=n, seats=count, error=v, retry=replay.get(n)) for n, v in errors.items()]
    return stats, faults


def write_coverage(out, summary, filename="paired.csv"):
    """Join only completed sweeps. Do not reuse older receipts with new plans."""
    if summary["names"] != summary["paired"]:
        raise ValueError("incomplete paired coverage")
    catalog = {}
    if summary["namedSuite"]:
        proof = json.loads((out / "catalog/catalog-cases.json").read_bytes())
        if proof["missing"] or proof["suiteSHA256"] != summary["namedSuite"]["suiteSHA256"]:
            raise ValueError("unverified catalog suite")
        catalog = proof["cases"]
    bridge = {}
    if summary.get("bridgeSuite"):
        proof = json.loads((out / "bridge/catalog-cases.json").read_bytes())
        if proof["missing"] or proof["suiteSHA256"] != summary["bridgeSuite"]["suiteSHA256"]:
            raise ValueError("unverified bridge suite")
        bridge = proof["cases"]
    tables = {}
    sources = {}
    for count in SIZES:
        folder = out / str(count)
        stats = summary["tables"][str(count)]
        for key in ("plan", "report"):
            if sha(folder / f"{key}.jsonl") != stats[f"{key}SHA256"]:
                raise ValueError(f"stale {count}-seat {key}")
        with (folder / "plan.jsonl").open(encoding="utf8") as plan_file:
            plan = [json.loads(line) for line in plan_file]
        with (folder / "report.jsonl").open(encoding="utf8") as report:
            table, faults = assess(plan, map(json.loads, report))
        if faults or stats["exit"] or len(table) != summary["names"]:
            raise ValueError("incomplete or failed results")
        for row in plan:
            name = row["name"]
            if row["seats"] != count:
                raise ValueError("plan from wrong seat count")
            if summary["namedSuite"] and row["baseline_extra"] and not catalog.get(name):
                raise ValueError("missing named case for " + name)
            if summary.get("bridgeSuite") and not row["baseline_extra"] and not bridge.get(name):
                raise ValueError("missing bridge case for " + name)
            sources[name] = row.get("source", "补充局面")
        tables[count] = table
    if tables[2].keys() != tables[4].keys():
        raise ValueError("different rosters")

    def action(row):
        return "延缓施放" if row["action"] == "suspend" else "施放"

    with (out / filename).open("x", encoding="utf-8-sig", newline="") as out_file:
        writer = csv.writer(out_file)
        writer.writerow(["牌名", "局面来源", "双人出牌", "四人出牌", "双人牌手目标分支",
                         "四人牌手目标分支", "一人退出后分支", "双桌补充效果断言", "独立卡库专项用例", "桥接专项用例"])
        for name in sorted(sources):
            a, b = tables[2][name], tables[4][name]
            writer.writerow([name, sources[name], action(a), action(b), a["targets"].bit_count(),
                             b["targets"].bit_count(), b["after_exit"].bit_count(),
                             "通过" if a["effect_asserted"] and b["effect_asserted"] else "—",
                             " | ".join(catalog.get(name, [])), " | ".join(bridge.get(name, []))])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--exe", type=Path, required=True, help="Rust mtgb-sa libtest executable")
    p.add_argument("--cards", type=Path, required=True, help="matching mtgb-cards.rs")
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--suite", type=Path, help="also run named catalog_suite tests for extra.json")
    p.add_argument("--bridge", action="store_true", help="also run the full named bridge test suite")
    p.add_argument("--timeout", type=int, default=900)
    p.add_argument("--name", action="append", help="run one or more names at both sizes")
    p.add_argument("--recheck", type=Path, help="rebuild fixtures for a previous failures.jsonl")
    args = p.parse_args()
    exe = args.exe.resolve(strict=True)
    out = args.output.resolve()
    names = set(args.name or [])
    if args.recheck:
        with args.recheck.open(encoding="utf8") as f:
            names.update(json.loads(line)["name"] for line in f)
        if not names:
            p.error("no failures to recheck")
    out.mkdir(parents=True)
    ident = {"testSHA256": sha(exe), "cardsSHA256": sha(args.cards), "rosterSHA256": sha(ROSTER)}
    base = prepare(out, args.cards, names)
    results = {}
    failures = []
    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = {s: pool.submit(paired_job, exe, out, base, s, args.timeout) for s in SIZES}
        for s, task in tasks.items():
            results[s], issues = task.result()
            failures.extend(issues)
    emit(out / "failures.jsonl", failures)
    both = len(base) - len({f["name"] for f in failures})
    summary = dict(**ident, names=len(base), paired=both, tables={str(k): v for k, v in results.items()},
                   effectRosterSHA256=sha(EFFECTS), namedSuite=None)
    if args.suite and any(r["baseline_extra"] for r in base):
        hand_extra.run(args.suite, out / "extra.json", out / "catalog", 3)
        evidence = json.loads((out / "catalog/catalog-cases.json").read_bytes())
        summary["namedSuite"] = {k: v for k, v in evidence.items() if k != "cases"}
    if args.bridge and any(not r["baseline_extra"] for r in base):
        names = [r["name"] for r in base if not r["baseline_extra"]]
        (out / "bridge.json").write_text(json.dumps(names, ensure_ascii=False), encoding="utf8")
        hand_extra.run(exe, out / "bridge.json", out / "bridge", 3)
        evidence = json.loads((out / "bridge/catalog-cases.json").read_bytes())
        summary["bridgeSuite"] = {k: v for k, v in evidence.items() if k != "cases"}
    if not failures:
        write_coverage(out, summary)
    text = json.dumps(summary, ensure_ascii=False, indent=2)
    (out / "summary.json").write_text(text + "\n", encoding="utf8")
    print(text)
    if sha(exe) != ident["testSHA256"] or sha(args.cards) != ident["cardsSHA256"]:
        raise SystemExit("inputs changed while running")
    if failures:
        raise SystemExit(f"{len(failures)} failures, see {out / 'failures.jsonl'}")


if __name__ == "__main__":
    main()
