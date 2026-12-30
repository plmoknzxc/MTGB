"""Run a libtest suite and attribute successful, named tests to a supplemental roster.

The suite covers rule-specific scenarios. It must not be counted as a separate
pair of two- and four-seat runs. Supply the compiled test executable explicitly.
"""
import argparse
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def collect(stdout, stderr, roster):
    summary = re.findall(
        r"^test result: ok\. (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;",
        stdout, re.M,
    )
    if len(summary) != 1 or int(summary[0]) < 1:
        raise ValueError("incomplete or unsuccessful test suite")
    passing = set(re.findall(r"^test (\S+) \.\.\. ok\s*$", stdout, re.M))
    if len(passing) != int(summary[0]):
        raise ValueError("missing or repeated test result lines")
    found = defaultdict(set)
    for line in stderr.splitlines():
        if line.startswith("MTGB_CASE\t"):
            _, case, name = line.split("\t")
            if case not in passing or not name:
                raise ValueError(f"unverified case attribution {line!r}")
            found[name].add(case)
    if not found:
        raise ValueError("missing MTGB_CASE evidence")
    cases = {name: sorted(found[name]) for name in sorted(roster)}
    return {
        "passedTests": len(passing),
        "requestedNames": len(roster),
        "missing": [name for name, tests in cases.items() if not tests],
        "pairs": sum(map(len, cases.values())),
        "cases": cases,
    }


def run(exe, roster_file, output, jobs):
    raw = json.loads(roster_file.read_text(encoding="utf-8-sig"))
    if not isinstance(raw, (list, dict)) or not raw or not all(
        isinstance(name, str) and name.strip() for name in raw
    ) or len(set(raw)) != len(raw):
        raise ValueError("expected a nonempty roster of unique names")
    output.mkdir(parents=True, exist_ok=False)
    stdout, stderr = output / "catalog.out", output / "catalog.err"
    command = [str(exe.resolve(strict=True)), "--nocapture", f"--test-threads={jobs}"]
    env = dict(os.environ, MTGB_SA_EVIDENCE="1", RUST_MIN_STACK="67108864")
    # The full bridge suite must not inherit a partial plan from its caller.
    for key in ("MTGB_SA_FOUR_PLAN", "MTGB_SA_FOUR_REPORT"):
        env.pop(key, None)
    identity = {"suiteSHA256": digest(exe), "rosterSHA256": digest(roster_file)}
    with stdout.open("wb") as out, stderr.open("wb") as err:
        proc = subprocess.run(command, cwd=Path(__file__).parent, env=env, stdout=out, stderr=err)
    if proc.returncode:
        failed = re.findall(r"^test (\S+) \.\.\. FAILED$", stdout.read_text(encoding="utf8"), re.M)
        for i, case in enumerate(failed):
            with (output / f"retry-{i}.log").open("wb") as retry:
                subprocess.run([*command, "--exact", case], cwd=Path(__file__).parent,
                               env=env, stdout=retry, stderr=subprocess.STDOUT)
        proc.check_returncode()
    report = collect(stdout.read_text(encoding="utf8"), stderr.read_text(encoding="utf8"), raw)
    report.update(identity)
    (output / "catalog-cases.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf8",
    )
    print(json.dumps({k: v for k, v in report.items() if k != "cases"}, ensure_ascii=False))
    if report["missing"]:
        raise SystemExit("supplemental roster has no named tests for some cards")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", required=True, type=Path)
    parser.add_argument("--roster", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--jobs", type=int, default=3, choices=range(1, 9))
    args = parser.parse_args()
    run(args.suite, args.roster, args.output, args.jobs)
