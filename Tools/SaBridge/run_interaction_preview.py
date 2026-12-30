"""Build isolated menu replays for Windows and Linux, then independently grade every path."""
import argparse
import json
import os
from pathlib import Path
import subprocess

import bulk_preview as bulk
from component_lab import BASE, encode, require, sha

BRIDGE = Path("Tools/SaBridge")
CACHE = Path(".tools/sa-check-current/build-cache")
TARGET = "x86_64-unknown-linux-musl"
SYSTEMS = ("win", "linux")


def fingerprint(folder, number):
    inputs = bulk.load(folder / "inputs.json")
    require(inputs["baseline"] == number and inputs["scope"] == "diagnostic_only", "wrong cohort")
    files = {"cards.rs", "cards.rs.faces", "requests.jsonl", "expected.json", "tokens.json"}
    require(set(inputs["files"]) == files, "missing inputs")
    for name, digest in inputs["files"].items():
        require(sha((folder / name).read_bytes()) == digest, "changed input " + name)
    source = list((BRIDGE / "src").rglob("*.rs"))
    source += [BRIDGE / path for path in (
        "examples/interaction_matrix.rs", "examples/validation_matrix.rs", "tests/support/component_lab.rs",
        "rules/engine.patch", "rules/build.rs", "rules/prepare.py", "rules/src/lib.rs",
        "rules/Cargo.toml", "Cargo.toml", "Cargo.lock", "interaction_preview.py", "run_interaction_preview.py",
        "bulk_preview.py")]
    source += [folder / "inputs.json", CACHE / "mtgb-printings.tsv", CACHE / "mtgb-name-faces.txt"]
    return sha(encode({str(p): sha(p.read_bytes()) for p in source}))


def build_and_run(folder, system, stamp):
    linux = system == "linux"
    env = dict(os.environ, CARGO_TARGET_DIR=str(CACHE.resolve()),
               CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="rust-lld",
               MTGB_SA_CARDS=str((folder / "cards.rs").resolve()),
               MTGB_SA_PRINTINGS=str((CACHE / "mtgb-printings.tsv").resolve()),
               MTGB_SA_NAME_INDEX=str((CACHE / "mtgb-name-faces.txt").resolve()),
               MTGB_SA_DIAGNOSTIC_TOKENS=str((folder / "tokens.json").resolve()))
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
    library = folder / f"libmtgb_sa_{system}.rlib"
    exe = folder / ("interaction-linux" if linux else "interaction.exe")
    subprocess.run([*flags, "--crate-type=rlib", "--crate-name=mtgb_sa", BRIDGE / "src/printing.rs",
                    "-o", library], check=True, env=env)
    subprocess.run([*flags, "--extern", f"mtgb_sa={library}", BRIDGE / "examples/interaction_matrix.rs",
                    "-o", exe], check=True, env=env)
    command = [exe.as_posix(), (folder / "requests.jsonl").as_posix()]
    if linux:
        command = ["wsl.exe", "-d", "Ubuntu", "--exec", "env",
                   f"MTGB_SA_DIAGNOSTIC_TOKENS={folder.as_posix()}/tokens.json", *command]
    raw = subprocess.run(command, stdout=subprocess.PIPE, env=env, check=True, timeout=360).stdout
    (folder / f"{system}.jsonl").write_bytes(raw)
    (folder / f"{system}-receipt.json").write_bytes(encode(dict(system=system, stamp=stamp, result=sha(raw))))


def grade(folder, stamp):
    names = bulk.load(folder / "inputs.json")["names"]
    expected = bulk.load(folder / "expected.json")
    ids = [json.loads(line)["id"] for line in (folder / "requests.jsonl").read_bytes().splitlines()]
    require(ids and len(ids) == len(expected) and set(ids) == expected.keys(), "incomplete requests")
    tasks = {key: (None, *expected[key]) for key in ids}
    require(len(names) == len(set(names)) and set(names) == {v[2] for v in tasks.values()}, "missing name")
    errors = {}
    for system in SYSTEMS:
        raw = (folder / f"{system}.jsonl").read_bytes()
        receipt = bulk.load(folder / f"{system}-receipt.json")
        require(receipt == dict(system=system, stamp=stamp, result=sha(raw)), "stale " + system)
        rows = list(map(json.loads, raw.splitlines()))
        require(all(row.get("menu") is True for row in rows), "missing menu evidence")
        for name, reasons in bulk.assess(tasks, rows).items():
            errors.setdefault(name, {})[system] = reasons
    return dict(scope="diagnostic_only", stamp=stamp, names=len(names), paths=len(ids),
                passed=sorted(set(names) - errors.keys()), failed=errors)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline", type=int)
    cli.add_argument("mode", choices=[*SYSTEMS, "report", "both"], nargs="?", default="both")
    args = cli.parse_args()
    folder = BASE / "automation" / f"baseline{args.baseline}" / "interaction"
    stamp = fingerprint(folder, args.baseline)
    for system in SYSTEMS:
        if args.mode in (system, "both"):
            build_and_run(folder, system, stamp)
            require(stamp == fingerprint(folder, args.baseline), "sources changed while running")
    if args.mode not in SYSTEMS:
        result = grade(folder, stamp)
        (folder / "summary.json").write_bytes(encode(result))
        print(len(result["passed"]), "/", result["names"], "names,", result["paths"], "paths per platform")
        return int(bool(result["failed"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
