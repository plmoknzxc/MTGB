"""Exercise the special-zone engine against the packaged SA card set.

Run with python -B Tools/SaBridge/variants/check.py <cargo release/deps directory>.
The dependencies must be from the locked native bridge build. No editor, display,
network, installed game, or modifications to Cargo checkouts are needed.
"""
from pathlib import Path
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

from registry import prepare

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parent
sys.path.insert(0, str(BRIDGE))
import catalog


def build(deps, work):
    def run(cmd, cwd=BRIDGE):
        subprocess.run(cmd, env=env, cwd=cwd, check=True)

    env = dict(os.environ, OUT_DIR=str(work), RUST_MIN_STACK="67108864",
               CARGO=os.getenv("CARGO", "cargo"), MTGB_SA_VARIANTS=str(work/"variants.jsonl"),
               MTGB_SA_CARDS=str(work/"mtgb-cards.rs"), MTGB_SA_PRINTINGS=str(work/"mtgb-printings.tsv"),
               MTGB_SA_NAME_INDEX=str(work/"mtgb-name-faces.txt"))
    meta = json.loads(subprocess.check_output(
        [env["CARGO"], "metadata", "--locked", "--offline", "--format-version", "1"], cwd=BRIDGE))
    meter, = [p for p in meta["packages"] if p["name"] == "mtg-meter"]
    root = Path(meter["manifest_path"]).parents[2]
    revision, scripts, tokens, *_ = catalog.load_sources(root)
    cards = prepare(scripts)
    authored = ('@card:Elvish Impersonators', 'mtgb_attendee', 'mtgb_balloon', 'mtgb_confidant', 'mtgb_covert', 'mtgb_gold_dragon', 'mtgb_hat', 'mtgb_party_cleric', 'mtgb_party_fighter', 'mtgb_party_rogue', 'mtgb_party_wizard', 'mtgb_pizza', 'mtgb_rogue', 'mtgb_skeleton', 'mtgb_spectrum', 'mtgb_spy', 'mtgb_urza_assassin', 'mtgb_urza_beast', 'mtgb_urza_cat', 'mtgb_urza_demon', 'mtgb_urza_elemental', 'mtgb_urza_green', 'mtgb_urza_octopus', 'mtgb_urza_soldier', 'mtgb_urza_wurm', 'mtgb_warrior', 'r_1_1_goblin_cant_block', 'u_1_1_beeble', 'w_1_2_soldier_defender')
    for key, script in json.loads((HERE/"tokens.json").read_bytes()).items():
        if key not in authored and tokens.get(key) != script:
            raise ValueError("Stale auxiliary token " + key)
    with (work/"variants.jsonl").open("w", encoding="utf8", newline="\n") as f:
        for r in cards.values():
            print(json.dumps(r, ensure_ascii=False, separators=(",", ":")), file=f)
    del scripts, tokens
    catalog.build(root, work/"mtgb-name-faces.txt")
    # rustc defaults to many concurrent backends, which is expensive for the card table.
    if os.name == "nt":
        import ctypes
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.CreateSemaphoreW.restype = ctypes.c_void_p
        sem = f"mtgb-sa-qa-{os.getpid()}"
        if not kernel.CreateSemaphoreW(None, 0, 1, sem):
            raise ctypes.WinError(ctypes.get_last_error())
        env["CARGO_MAKEFLAGS"] = "-j --jobserver-auth=" + sem
    run([sys.executable, "-B", "-X", "utf8", "prepare.py"], BRIDGE/"rules")
    base = ["rustc", "--edition=2021", "-C", "debuginfo=0", "-C", "codegen-units=32",
            "-L", f"dependency={deps}", "-L", f"dependency={work}"]
    def dep(name):
        lib, = deps.glob("lib" + name + "-*.rlib")
        return ["--extern", f"{name}={lib}"]
    base += dep("serde") + dep("serde_json")
    rules = work/"libmtgb_sa_rules.rlib"
    run(base + dep("mtg_meter") + ["--crate-type=rlib", "--crate-name", "mtgb_sa_rules",
                                  BRIDGE/"rules/src/lib.rs", "-o", rules])
    base += ["--extern", f"mtg_engine={rules}"]
    lib = work/"libmtgb_sa.rlib"
    run(base + ["--crate-type=rlib", "--crate-name", "mtgb_sa", BRIDGE/"src/printing.rs", "-o", lib])
    # Generic executable names can trigger automatic game recording on Windows.
    exe = work/("mtgb-sa-qa-variants.exe" if os.name == "nt" else "mtgb-sa-qa-variants")
    link = ["-C", "link-arg=/STACK:33554432"] if os.name == "nt" else []
    run(base + link + ["--extern", f"mtgb_sa={lib}", "--test", HERE/"verify.rs", "-o", exe])
    run([exe, "--test-threads=1", "--nocapture"])
    print(revision, len(cards), "auxiliary names", sum(len(r["printings"]) for r in cards.values()), "printings")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("deps", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mtgb-sa-variants-") as work:
        build(args.deps.resolve(strict=True), Path(work).resolve())
