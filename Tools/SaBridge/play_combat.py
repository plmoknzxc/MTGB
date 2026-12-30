"""Run the existing combat assertions on just the frozen entry cohort, without promoting it."""
from collections import Counter
import csv
import json
import os
from pathlib import Path
import re
import subprocess

from play_decisions import ROOT, pc, play, require, sha, encode


def combat(folder):
    cases = play.read_rows(folder, "cases.jsonl")
    wanted = {case["name"] for case in cases}
    rows = (folder / "cards.rs").read_text(encoding="utf8").splitlines()[1:-1]
    selected = []
    for row in rows:
        if 'event: "play_entry"' in row:
            selected.append(row)
    require(len(selected) == len(wanted) == 500, "changed entry cohort")
    # Only the iteration set is narrow. All blockers and companions stay in the worker DB.
    source = folder / "combat_sample.rs"
    tests = (play.BRIDGE / "tests/catalog_combat.rs").resolve()
    source.write_bytes(('''extern crate self as mtgb_sa;
pub use worker::*;
pub static CARDS: &[Printing] = &[
''' + "\n".join(selected) + '''
];
include!(env!("SAMPLE_PROBE"));
#[path = "''' + tests.as_posix() + '''"]
mod checks;
''').encode())
    deps = play.CACHE / "release/deps"
    flags = ["rustc", "--test", "--edition=2021", "-C", "opt-level=1", "-C", "debuginfo=0",
             "-L", f"dependency={deps}", "--extern", f"worker={folder / 'libplay_win.rlib'}"]
    for package in ("mtgb_sa_rules", "serde", "serde_json"):
        lib, = deps.glob(f"lib{package}-*.rlib")
        alias = "mtg_engine" if package == "mtgb_sa_rules" else package
        flags += ["--extern", f"{alias}={lib}"]
    binary = folder / "combat_sample.exe"
    subprocess.run([*flags, source, "-o", binary], check=True, env=dict(os.environ,
                   SAMPLE_PROBE=str((play.BRIDGE / "examples/support/play_dependencies.rs").resolve()),
                   SAMPLE_TOKENS=str((folder / "tokens.json").resolve())))
    with (folder / "combat_sample.log").open("wb") as log:
        subprocess.run([binary, "--exact", "checks::every_admitted_creature_attacks_and_checks_evasion",
                        "--nocapture"], check=True, env=dict(os.environ, MTGB_SA_EVIDENCE="1"),
                       stdout=log, stderr=subprocess.STDOUT, timeout=300)
    output = (folder / "combat_sample.log").read_text(encoding="utf8")
    observed = re.findall(r"^MTGB_CASE\t[^\t]+\t(.+)$", output, re.M)
    require(Counter(observed) == Counter(wanted), "missing or duplicate combat coverage")
    deps = {n: json.loads(s) for n, s in re.findall(r"^DEPENDENCY\t([^\t]+)\t(.+)$", output, re.M)}
    require(set(deps) == wanted, "missing dependency scan")
    return sorted(observed), deps


def replay_subset(folder, dependencies):
    """Make sure a full fixture library isn't hiding an unrelated token dependency."""
    registry = (folder / "cards.rs").read_text(encoding="utf8")
    active = set(re.findall(r'TokenSpec \{ key: "([^"]+)"', registry))
    needed = {k for values in dependencies.values() for k in values}
    templates = pc.bulk.load(folder / "tokens.json")
    require(active and not active.intersection(needed), "wrong token catalog")
    subset = encode({k: templates[k] for k in sorted(active | needed)})
    for sub in ("", "miss"):
        src = folder / sub
        dest = folder / "subset" / sub
        dest.mkdir(parents=True, exist_ok=True)
        for name in ("cases.jsonl", "reference.json", "clicks.json"):
            (dest / name).write_bytes((src / name).read_bytes())
        (dest / "tokens.json").write_bytes(subset)
        for mode, previous in [("decision_frames", "trace.jsonl"), ("decision_check", "win.jsonl")]:
            result = subprocess.run([folder / "play.exe", dest, mode], check=True,
                                    stdout=subprocess.PIPE, timeout=420)
            (dest / previous).write_bytes(result.stdout)
            require(play.read_rows(dest, previous) == play.read_rows(src, previous),
                    f"changed {previous} for {dest}")
    return len(active), len(needed)


def catalog_report(folder, dependencies):
    import pipeline as pipe
    original = {s.splitlines()[0][5:]: s for s in pc.bulk.load(folder.parent / "reference.json")}
    tested = {s.splitlines()[0][5:]: s for s in pc.bulk.load(folder / "reference.json")}
    profiles = []
    with (folder / "接入核查.csv").open("w", encoding="utf-8-sig", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(["序号", "牌名", "英文名", "印刷", "进场回放", "战斗用例", "正式规则匹配", "脚本差异", "新增模板依赖"])
        for case in play.read_rows(folder, "cases.jsonl"):
            name = case["name"]
            script = original[name]
            require(sha(script.encode()) == case["script_sha256"], "original changed " + name)
            match = (pipe.profile(script) or pipe.modular.profile(script) or pipe.target_chain.profile(script)
                     or pipe.creature_aura.profile(script) or pipe.static_scope.profile(script))
            if match:
                profiles.append(name)
            writer.writerow([case["seq"], case["zh"], name, case["key"], "通过", "通过",
                             "匹配" if match else "待补", "需核对" if script != tested[name] else "",
                             "、".join(dependencies[name])])
    return profiles


if __name__ == "__main__":
    def fingerprints():
        files = [play.BRIDGE / name for name in ("tests/catalog_combat.rs", "tests/support/mod.rs",
                 "tests/support/aura_evasion.rs", "tests/support/batch82.rs", "scope_cases.tsv")]
        files.extend([Path(__file__), ROOT / "libplay_win.rlib", play.BRIDGE / "examples/support/play_dependencies.rs"])
        return {str(f): sha(f.read_bytes()) for f in files} | pc.inputs(ROOT)

    before = fingerprints()
    require(pc.bulk.load(ROOT / "summary.json")["inputs"] == pc.inputs(ROOT), "rerun decisions")
    for system in ("win", "wsl"):
        pc.replay(ROOT, system, verify=True)
    names, deps = combat(ROOT)
    active, added = replay_subset(ROOT, deps)
    profiles = catalog_report(ROOT, deps)
    require(before == fingerprints(), "changed inputs")
    (ROOT / "combat_sample.json").write_bytes(encode(dict(
        scope="diagnostic_windows_combat_with_fixture_tokens", names=names, dependencies=deps, inputs=before, installed=0)))
    print("Diagnostic combat", len(names), "catalog templates", active, "extra", added,
          "profile matches", len(profiles))
