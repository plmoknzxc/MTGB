"""Freeze two independent creature cohorts. The second is regression only. No registry writes."""
import argparse
import csv
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import bulk_preview as bulk
import interaction_preview as preview
from component_lab import BASE, encode, sha, require
from modular import localized
from run_interaction_preview import CACHE, BRIDGE, TARGET

UNITY = Path("Assets/Scripts/Editor/SaBatchPlayValidation.cs")
SIZE = 500
LANDS = dict(zip("WUBRG", ("Plains", "Island", "Swamp", "Mountain", "Forest")))
ENTRY = re.compile(r"^T:Mode\$ ChangesZone \| Origin\$ Any \| Destination\$ Battlefield \| ValidCard\$ Card.Self \| Execute\$ (\w+) \| TriggerDescription", re.M)


def eligible(script, fresh):
    if not re.search(r"^Types:(?:Legendary )?(?:Artifact )?Creature ", script, re.M):
        return False
    if not re.search(r"^PT:[1-9]\d*/[1-9]\d*$", script, re.M):
        return False
    if not re.search(r"^ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*$", script, re.M):
        return False
    if re.search(r"^(?:A:|R:|S:|ALTERNATE|K:(?!(?:Flying|Reach|Trample|Vigilance|Haste|Menace|Lifelink|Deathtouch|Flash|First Strike|Double Strike)$))", script, re.M):
        return False
    triggers = re.findall("^T:", script, re.M)
    return (len(triggers) == 1 and bool(ENTRY.search(script))) if fresh else not triggers


def make_case(c, script, fresh, seq):
    name = c["name"]
    require(sha(script.encode()) == c["script_sha256"], "script changed")
    p, t = map(int, re.search(r"^PT:(\d+)/(\d+)", script, re.M).groups())
    mana = re.search(r"^ManaCost:(.*)", script, re.M)[1].split()
    lands = [land for cost in mana for land in ([LANDS[cost]] if cost in LANDS else ["Forest"] * int(cost))]
    seat = dict(hand=[name], battlefield=lands, life=30, library=["Island"] * 20)
    other = dict(hand=[], battlefield=[], life=30, library=["Forest"] * 20)
    if fresh:
        other.update(battlefield=["Runeclaw Bear", "Bone Saw"], graveyard=["Storm Crow"])
        seat.update(graveyard=["Fugitive Wizard", "Holy Day"], battlefield=lands + ["Storm Crow"])
    fixture = dict(name="play", players=[seat, other], start=dict(turn=5, phase="main1", active=0))
    key = min(k for k, v in c["prints"].items() if v == ("outside_batch" if fresh else "active"))
    return dict(name=name, key=key, zh=c["zh"], seq=seq, fresh=fresh, fixture=fixture,
                script_sha256=c["script_sha256"], power=p, toughness=t, cost=len(lands),
                double="K:Double Strike\n" in script, lifelink="K:Lifelink\n" in script)


def prepare(folder, args):
    inventory = (BASE / f"batch{args.baseline}" / "cards.jsonl").read_bytes()
    scripts, _ = bulk.matrix.verified_sources(inventory, bulk.load(args.scripts))
    names = localized()
    plans = []
    rows = list(map(json.loads, inventory.splitlines()))
    originals = (CACHE / "mtgb-cards.rs").read_text(encoding="utf8").splitlines()
    require(originals[0] == "&[" and originals[-1] == "]", "bad base")
    catalog = {json.loads(re.findall(r', name: ("(?:[^"\\]|\\.)*"), zh: ', line)[0]): line
               for line in originals[1:-1]}
    prints = dict(line.split("\t") for line in (CACHE / "mtgb-printings.tsv").read_text(encoding="utf8").splitlines())
    active = {c["name"] for c in rows if c["status"] == "active"}
    require(active <= catalog.keys(), "incomplete baseline")
    catalog = {n: catalog[n] for n in active}
    prints = {k: n for k, n in prints.items() if n in active}
    for fresh in (True, False):
        candidates = [c for c in rows if c["status"] == ("candidate" if fresh else "active") and
                      c["probe"] == "loaded" and c["zh"] and c["name"] in scripts and
                      eligible(scripts[c["name"]], fresh) and
                      (not fresh or re.search("[一-龥]", names.get(c["name"], "")))]
        # Stable sample, chosen before any attempt. Never replace a failed name.
        sample = sorted(candidates, key=lambda c: sha(("play-v1/" + c["name"]).encode()))[:SIZE]
        require(len(sample) == SIZE, "insufficient cohort")
        for c in sample:
            name = c["name"]
            case = make_case(c, scripts[name], fresh, len(plans) + 1)
            if fresh:
                require(name not in catalog and case["key"] not in prints, "catalog collision " + name)
                text = names[name].replace(r"\n", "\n").strip()
                line = preview.record(dict(c, text=text), scripts[name], c["zh"])
                # A normal creature cast goes through the ordinary priority menu.
                line = line.replace("payment: " + preview.quote(text), 'payment: ""', 1)
                catalog[name] = line.replace('event: "matrix_cast"', 'event: "play_entry"', 1)
                prints[case["key"]] = name
            else:
                require(name in catalog and prints.get(case["key"]) == name, "bad regression printing")
            plans.append(case)
    require(len({p["name"] for p in plans}) == 2 * SIZE, "duplicate")
    raw = b"".join(encode(p) + b"\n" for p in plans)
    cohort = folder / "cases.jsonl"
    require(not cohort.exists() or raw == cohort.read_bytes(), "frozen sample changed")
    cohort.write_bytes(raw)
    extra = set(LANDS.values()) | {"Storm Crow","Runeclaw Bear","Bone Saw","Holy Day","Fugitive Wizard"}
    (folder/"reference.json").write_bytes(encode([scripts[n] for n in sorted(extra | {p["name"] for p in plans})]))
    (folder / "cards.rs").write_bytes(("&[\n" + "\n".join(catalog[n] for n in sorted(catalog)) + "\n]\n").encode())
    (folder / "cards.rs.faces").write_bytes((CACHE / "mtgb-cards.rs.faces").read_bytes())
    (folder / "printings.tsv").write_bytes("".join(f"{k}\t{v}\n" for k, v in sorted(prints.items())).encode())
    prior = folder.parent / "interaction"
    tokens = (prior / "tokens.json").read_bytes()
    require(sha(tokens) == bulk.load(prior / "inputs.json")["signature"]["tokens"], "changed tokens")
    (folder / "tokens.json").write_bytes(tokens)
    print("frozen", sha(raw), len(plans))


def build(folder, linux=False):
    env = dict(os.environ, CARGO_TARGET_DIR=str(CACHE.resolve()),
               CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="rust-lld",
               MTGB_SA_CARDS=str((folder / "cards.rs").resolve()),
               MTGB_SA_PRINTINGS=str((folder / "printings.tsv").resolve()),
               MTGB_SA_NAME_INDEX=str((CACHE / "mtgb-name-faces.txt").resolve()))
    subprocess.run(["cargo", "build", "--manifest-path", BRIDGE / "Cargo.toml", "--offline",
                    "--release", "--locked", "-p", "mtgb-sa-rules",
                    *(["--target", TARGET] if linux else [])], check=True, env=env)
    deps = (CACHE / TARGET if linux else CACHE) / "release/deps"
    flags = ["rustc", "--edition=2021", "-C", "opt-level=1", "-C", "debuginfo=0", "-L", f"dependency={deps}"]
    if linux:
        flags += ["--target", TARGET, "-C", "linker=rust-lld", "-L", f"dependency={CACHE}/release/deps"]
    for package in ("mtgb_sa_rules", "serde", "serde_json"):
        lib, = deps.glob(f"lib{package}-*.rlib")
        alias = "mtg_engine" if package == "mtgb_sa_rules" else package
        flags += ["--extern", f"{alias}={lib}"]
    checkout = Path(os.environ["CARGO_HOME"]) / "git/checkouts/sa-engine-b14f4909d7325a5b/b49fb2d"
    rev = subprocess.check_output(["git", "-C", checkout, "rev-parse", "HEAD"], text=True).strip()
    require(rev == "b49fb2d64dd91bc4cef06ae0cfcad0c2cead17a4" and
            not subprocess.check_output(["git","-C",checkout,"status","--porcelain","--","crates/mtg-engine/src"]),
            "upstream engine changed")
    env["CARGO_MANIFEST_DIR"] = str(checkout / "crates/mtg-engine")
    meter, = deps.glob("libmtg_meter-*.rlib")
    upstream = (folder.parent if folder.name in ('choices','decisions') else folder) / ("libstock_linux.rlib" if linux else "libstock_win.rlib")
    if not upstream.exists() or upstream.stat().st_mtime < meter.stat().st_mtime:
        subprocess.run([*flags, "--extern", f"mtg_meter={meter}", "--crate-type=rlib", "--crate-name=stock",
                        checkout / "crates/mtg-engine/src/lib.rs", "-o", upstream], check=True, env=env)
    flags += ["--extern", f"stock={upstream}"]
    library = folder / ("libplay_linux.rlib" if linux else "libplay_win.rlib")
    exe = folder / ("play-linux" if linux else "play.exe")
    subprocess.run([*flags, "--crate-type=rlib", "--crate-name=mtgb_sa", BRIDGE / "src/printing.rs",
                    "-o", library], check=True, env=env)
    subprocess.run([*flags, "--extern", f"mtgb_sa={library}", BRIDGE / "examples/play_batch.rs",
                    "-o", exe], check=True, env=env)


def read_rows(folder, file):
    return list(map(json.loads, (folder/file).read_bytes().splitlines()))


def identity(rows):
    return [(row["seq"], row["name"]) for row in rows]


def clicks(cases, frames, receipts):
    require(identity(cases) == identity(frames) == identity(receipts), "missing or reordered UI rows")
    valid, failed = {}, {}
    for c, frame, response in zip(cases, frames, receipts):
        name = c["name"]
        snapshot = frame["result"]
        if snapshot.get("error") or response.get("error"):
            failed[name] = snapshot.get("error") or response["error"]
            continue
        view = snapshot["view"]
        card, = view["players"][0]["hand"]
        index = response["index"]
        if (snapshot["key"] == response["key"] == card["printingKey"] == c["key"]
                and view["request"]["requestId"] == c["seq"] and view["request"]["kind"] == "InputPassPriority"
                and response["calls"] == 1 and isinstance(index, int) and index == snapshot["index"]
                and 0 <= index < len(view["request"]["options"])
                and view["request"]["options"][index]["id"] == "card:" + str(card["id"])):
            valid[name] = index
        else:
            failed[name] = "hand callback mismatch"
    return valid, failed


def input_ids(folder):
    paths = [folder/x for x in ("cases.jsonl","cards.rs","cards.rs.faces","tokens.json","printings.tsv",
                                  "reference.json","frames.jsonl","unity.jsonl","clicks.json")]
    paths += [UNITY, BRIDGE/"examples/play_batch.rs", BRIDGE/"rules/engine.patch", BRIDGE/"Cargo.lock"]
    paths += sorted((BRIDGE/"src").rglob("*.rs"))
    return {str(path): sha(path.read_bytes()) for path in paths}


def collect(folder):
    cases = read_rows(folder,"cases.jsonl")
    require(len(cases) == SIZE * 2 and len(set(c["name"] for c in cases)) == len(cases), "invalid sample")
    require(all(c["seq"] == i+1 and c["fresh"] == (i<SIZE) for i,c in enumerate(cases)), "bad cohort order")
    require((folder/"unity.jsonl").stat().st_mtime_ns >= (folder/"frames.jsonl").stat().st_mtime_ns,
            "rerun Unity after projecting new frames")
    return cases, clicks(cases, read_rows(folder,"frames.jsonl"), read_rows(folder,"unity.jsonl"))


def bind(folder):
    cases, (valid, _) = collect(folder)
    (folder/"clicks.json").write_bytes(encode(valid))
    print("Unity", len(valid), "/", len(cases))


def execute(folder, system):
    inputs = input_ids(folder)
    linux = system == "wsl"
    runner = folder / ("play-linux" if linux else "play.exe")
    cmd = [runner.as_posix(),folder.as_posix(),"check"]
    if linux:
        cmd = ["wsl.exe","-d","Ubuntu","--exec", *cmd]
    raw = subprocess.run(cmd, stdout=subprocess.PIPE, check=True, timeout=420).stdout
    require(inputs == input_ids(folder), "changed inputs")
    (folder/f"{system}.jsonl").write_bytes(raw)
    (folder/f"{system}.json").write_bytes(encode(dict(inputs=inputs, worker=sha(runner.read_bytes()), result=sha(raw))))


def evaluate(cases, ui_errors, win, linux):
    require(identity(win)==identity(linux)==identity(cases), "missing or reordered results")
    reports = {}
    for c, a, b in zip(cases, win, linux):
        status = "candidates" if c["fresh"] else "regression"
        group = reports.setdefault(status,dict(total=0, passed=[], failed={}))
        group["total"] += 1
        name = c["name"]
        error = ui_errors.get(name)
        result = a["result"]
        if not error:
            error = result.get("error") or result["human"].get("error") or result["ai"].get("error")
        if not error and (result["human"] != result["ai"] or a != b):
            error = "platform or AI mismatch"
        if not error and result["ai"].get("stage") != ("entry" if c["fresh"] else "combat"):
            error = "wrong end state"
        if error:
            group["failed"][name] = error
        else:
            group["passed"].append(name)
    return reports


def report(folder):
    cases,(valid,failed) = collect(folder)
    require(valid == bulk.load(folder/"clicks.json"), "click evidence changed")
    inputs = input_ids(folder)
    for system, exe in [("win","play.exe"),("wsl","play-linux")]:
        require(bulk.load(folder/f"{system}.json") == dict(inputs=inputs, worker=sha((folder/exe).read_bytes()),
                result=sha((folder/f"{system}.jsonl").read_bytes())), "stale "+system)
    groups = evaluate(cases,failed,read_rows(folder,"win.jsonl"),read_rows(folder,"wsl.jsonl"))
    passed = len(groups["candidates"]["passed"])
    target = passed * 10 >= SIZE * 9
    summary = dict(scope="play_diagnostic_only", sample=sha((folder/"cases.jsonl").read_bytes()),
                   unity=len(valid), groups=groups, single_scenario_target=target, installed=0)
    require(sha(subprocess.run([folder/"play.exe",folder,"frames"],check=True,stdout=subprocess.PIPE,
                               timeout=300).stdout)==inputs[str(folder/"frames.jsonl")], "stale Unity frames")
    with (folder/"核查明细.csv").open("w",encoding="utf-8-sig",newline="") as stream:
        writer=csv.writer(stream)
        writer.writerow(["序号","类别","中文名","英文名","印刷编号","Unity 拖放","对照结果","待核查"])
        for c in cases:
            group=groups["candidates" if c["fresh"] else "regression"]
            error=group["failed"].get(c["name"], "")
            reason={"entry trigger absent":"本局面未观察到进场触发，需核对合法目标",
                    "pending decision mismatch":"与上游 SA 的后续选择请求不同"}.get(error,error)
            writer.writerow([c["seq"],"新牌进场" if c["fresh"] else "旧牌战斗", c["zh"],c["name"],c["key"],
                             "通过" if c["name"] in valid else "未通过","待查" if error else "通过", reason])
    (folder/"summary.json").write_bytes(encode(summary))
    for label,group in groups.items():
        print(label,len(group["passed"]),"/",group["total"])
    return 0 if target else 2


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline", type=int)
    cli.add_argument("mode", choices=["prepare","build","linux","frames","bind","win","wsl","report","verify"])
    cli.add_argument("--scripts", type=Path, default=BASE/"wave180/raw.json")
    args = cli.parse_args()
    folder = BASE / "automation" / f"baseline{args.baseline}" / "play"
    folder.mkdir(exist_ok=True, parents=True)
    if args.mode == "verify":
        # Consume exactly one complete Unity pass. Never launch or close an interactive editor.
        bind(folder)
        for host in ("win","wsl"):
            execute(folder,host)
        return report(folder)
    if args.mode == "prepare":
        prepare(folder, args)
    elif args.mode == "frames":
        raw = subprocess.run([folder/"play.exe",folder,"frames"],stdout=subprocess.PIPE,check=True,timeout=300).stdout
        (folder/"frames.jsonl").write_bytes(raw)
    elif args.mode == "bind":
        bind(folder)
    elif args.mode in ("win","wsl"):
        execute(folder,args.mode)
    elif args.mode == "report":
        return report(folder)
    else:
        build(folder, args.mode == "linux")


if __name__ == "__main__":
    sys.exit(main())
