"""Run and replay independent auxiliary effects on two real table sizes."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
FAMILIES = {"vanguards": ("Vanguard",), "planes": ("Plane", "Phenomenon"), "schemes": ("Scheme",),
            "attractions": ("Attraction", "Contraption"), "agendas": ("Conspiracy",)}
SIZES = (2, 4)


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def emit(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False), encoding="utf8")


def verify_materials(path, catalog):
    """Check the script itself, not just the digest copied into the build output."""
    expected = {r["name"]: r for r in catalog}
    for line in path.read_bytes().splitlines():
        r = json.loads(line)
        item = expected.pop(r["name"], None)
        if (not item or any(item[k] != r[k] for k in ("kind", "index", "sha256", "printings"))
                or hashlib.sha256(r["script"].encode("utf8")).hexdigest() != r["sha256"]):
            raise ValueError(f"stale material: {r['name']}")
    if expected:
        raise ValueError(f"missing materials: {sorted(expected)}")


def compile_runner(args, families, out, catalog):
    target = args.target.resolve(strict=True)
    deps = target/"release"/"deps"
    exe = out/("mtgb-sa-qa-pairs.exe" if os.name == "nt" else "mtgb-sa-qa-pairs")
    cards = Path(os.environ.get("MTGB_SA_CARDS", target/"mtgb-cards.rs")).resolve(strict=True)
    materials = Path(str(cards)+".materials")
    cmd = ["rustc", "--edition=2021", "-C", "debuginfo=0", "-C", "codegen-units=32",
           "-C", "debug-assertions=no", "-A", "dead_code", "-L", f"dependency={deps}"]
    if os.name == "nt":
        cmd.extend(["-C", "link-arg=/STACK:67108864"])
    inputs = [cards, materials, Path(str(cards)+".variants"), HERE/"paired.rs", HERE/"special.jsonl", Path(__file__)]
    for name, alias in [("mtgb_sa", "mtgb_sa"), ("mtgb_sa_rules", "mtg_engine"),
                        ("serde", "serde"), ("serde_json", "serde_json")]:
        lib = max(deps.glob("lib"+name+"-*.rlib"), key=lambda p:p.stat().st_mtime_ns)
        inputs.append(lib)
        cmd.extend(["--extern", f"{alias}={lib}"])
    for f in families:
        cmd.extend(["--cfg", f])
        inputs.append(HERE/({"vanguards":"vanguard", "agendas":"conspiracy", "attractions":"attraction",
                              "planes":"planar", "schemes":"scheme"}[f]+".rs"))
    binding = {p.name:sha(p) for p in inputs}
    verify_materials(materials, catalog)
    with (out/"build.log").open("wb") as log:
        code = subprocess.run(cmd + [str(HERE/"paired.rs"), "-o", str(exe)], stdout=log,
            stderr=subprocess.STDOUT, env=dict(os.environ, MTGB_SA_CARDS=str(cards))).returncode
    if code:
        raise RuntimeError((out/"build.log").read_text(encoding="utf8", errors="replace")[-2500:])
    # An incompatible release library must fail once at startup, not once per card.
    with (out/"build.log").open("ab") as log:
        subprocess.run([exe], input=b"", stdout=log, stderr=log, timeout=args.timeout, check=True,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if binding != {p.name:sha(p) for p in inputs}:
        raise ValueError("source changed during compilation")
    emit(out/"inputs.json", dict(binding, runner=sha(exe)))
    return exe


def play(exe, jobs, out, tag, timeout):
    result = []
    with (out/(tag+".log")).open("wb") as log, (out/(tag+".jsonl")).open("x", encoding="utf8") as fp:
        while len(result) < len(jobs):
            chunk = jobs[len(result):]
            raw = "".join(json.dumps(j)+"\n" for j in chunk).encode()
            try:
                proc = subprocess.run([exe], input=raw, stdout=subprocess.PIPE, stderr=log,
                    timeout=timeout, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                data, code = proc.stdout, proc.returncode
            except subprocess.TimeoutExpired as error:
                data, code = error.stdout or b"", "timeout"
            lines = data.split(b"\n")
            tail = lines.pop()
            if len(lines) > len(chunk):
                raise ValueError("extra result")
            batch = list(map(json.loads, lines))
            if len(batch) != len(chunk):
                if not code:
                    raise ValueError("missing result")
                batch.append(dict(chunk[len(batch)], passed=False, tables=0, error=f"worker {code}"))
            elif code or tail:
                raise ValueError(f"unexpected process exit {code}")
            for j, r in zip(chunk, batch):
                if any(r[k] != v for k, v in j.items()) or (r["passed"] and r["tables"] < 1):
                    raise ValueError("bad result")
                print(json.dumps(r, ensure_ascii=False), file=fp, flush=True)
                if not r["passed"]:
                    print(tag, r["seats"], r["name"], r["error"][:250])
                result.append(r)
    return result


def missing_effects(summary_path, catalog):
    """Reconstruct a named backlog without counting registration or stack-only checks."""
    summary = json.loads(summary_path.read_bytes())
    log = summary_path.parent / summary["effectiveLog"]
    if sha(log) != summary["effectiveSha256"]:
        raise ValueError("historical ledger digest differs")
    # Host cards are in ordinary deck coverage, never auxiliary players.
    by_name = {r["name"]: r for r in catalog if r["kind"] != "Host"}
    prior = {}
    for row in map(json.loads, log.read_bytes().splitlines()):
        name, n = row["name"], row["seats"]
        if (n not in SIZES or (name, n) in prior or not row["passed"] or not row["observed"]
                or (name not in by_name and row["kind"] != "Sticker")):
            raise ValueError(f"invalid historical row: {name} {n}")
        if name in by_name and (row["kind"] != by_name[name]["kind"]
                                or row["key"] not in by_name[name]["printings"]):
            raise ValueError(f"changed historical identity: {name}")
        prior[name, n] = row
    names = {name for name, _ in prior}
    if (len(prior) != len(names)*2 or len(names) != summary["totals"]["names"]
            or not set(by_name).issubset(names)):
        raise ValueError("historical table pairs incomplete")
    pending = set()
    for name in names:
        a, b = (prior[name, n] for n in SIZES)
        if a["key"] != b["key"] or a["kind"] != b["kind"]:
            raise ValueError(f"different printings in pair: {name}")
        if not a.get("effect") or not b.get("effect"):
            pending.add(name)
    if len(names)-len(pending) != summary["totals"]["effect"] or pending-set(by_name):
        raise ValueError("historical effects mismatch or unhandled sticker")
    return pending


def summarize(rows, results, out):
    import csv
    if len(results) != 2*len(rows):
        raise ValueError("missing effect receipt")
    pairs = Counter()
    with (out/"effects.csv").open("x", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(["类别", "中文名", "牌名", "双人", "四人", "双人日志行", "四人日志行", "脚本摘要"])
        for i, row in enumerate(rows):
            pair = results[2*i:2*i+2]
            for size, r in zip(SIZES, pair):
                if (r["seats"] != size or type(r["passed"]) is not bool
                        or (r["passed"] and ("error" in r or r["tables"] < 1))
                        or any(r[k] != row[k] for k in ("name","index","kind","sha256"))):
                    raise ValueError(f"invalid pair for {row['name']}")
            if all(r["passed"] for r in pair):
                pairs[row["kind"]] += 1
            w.writerow([row["kind"], row["zh"], row["name"],
                        *("通过" if r["passed"] else "失败" for r in pair),
                        2*i+1, 2*i+2, row["sha256"]])
    return pairs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--target", type=Path, default=Path(os.getenv("CARGO_TARGET_DIR", HERE.parent/"target")))
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--family", action="append", choices=FAMILIES)
    p.add_argument("--name", action="append")
    p.add_argument("--baseline", type=Path, help="prior special-summary.json with its effective ledger")
    p.add_argument("--replay", type=Path, help="games.jsonl from a failed effects run")
    p.add_argument("--no-retry", action="store_true")
    p.add_argument("--timeout", type=int, default=180)
    a = p.parse_args()
    if a.timeout < 1 or (a.baseline or a.replay) and (a.family or a.name or (a.baseline and a.replay)):
        p.error("use one selection method and a positive timeout")
    catalog = list(map(json.loads, (HERE/"special.jsonl").read_bytes().splitlines()))
    if len({r["name"] for r in catalog}) != len(catalog):
        p.error("duplicate variant name")
    names = set(a.name or [])
    if a.baseline:
        names = missing_effects(a.baseline, catalog)
        if not names:
            p.error("baseline has no pending effects")
    if a.replay:
        names = {r["name"] for r in map(json.loads, a.replay.read_bytes().splitlines()) if not r["passed"]}
        if not names:
            p.error("no failures to replay")
    kinds = {k for f in (a.family or FAMILIES) for k in FAMILIES[f]}
    rows = [r for r in catalog if r["kind"] in kinds and (not names or r["name"] in names)]
    if not rows or (names and names != {r["name"] for r in rows}):
        p.error("unknown or empty case selection")
    families = [f for f, types in FAMILIES.items() if any(r["kind"] in types for r in rows)]
    jobs = [dict({k:r[k] for k in ("name", "index", "kind", "sha256")}, seats=n)
            for r in rows for n in SIZES]
    out = a.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    emit(out/"plan.json", jobs)
    exe = compile_runner(a, families, out, catalog)
    results = play(exe, jobs, out, "games", a.timeout)
    failed = [(j,r) for j,r in zip(jobs,results) if not r["passed"]]
    reproduced = 0
    if failed and not a.no_retry:
        for idx,(j,r) in enumerate(failed):
            replay, = play(exe,[j],out,f"replay-{idx}",a.timeout)
            reproduced += int(replay == r)
    pairs = summarize(rows, results, out)
    summary = dict(paired=sum(pairs.values()), pairedByKind=pairs, planned=len(jobs), failed=len(failed), reproduced=reproduced,
                   passed=len(results)-len(failed), games=sha(out/"games.jsonl"),
                   families=Counter(r["kind"] for r in rows))
    if a.baseline or a.replay:
        summary["selectionSHA256"] = sha(a.baseline or a.replay)
    emit(out/"summary.json",summary)
    print(summary)
    return bool(failed)


if __name__ == "__main__":
    raise SystemExit(main())
