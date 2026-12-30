"""Run every SA room-protocol regression against one specific platform build."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import traceback


def profile_identity(trial, worker, source):
    """Only resume the same executable, data, scripts, and validation code."""
    digest = hashlib.sha256()
    digest.update(repr((sys.platform, sys.version, sys.flags.optimize)).encode())
    for path in [worker, worker.with_name("printings.tsv"), trial, *sorted(
            p for p in source.iterdir() if p.suffix in {".py", ".json", ".jsonl", ".tsv"})]:
        digest.update(path.name.encode("utf8") + b"\0")
        with path.open("rb") as handle:
            for block in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(block)
        digest.update(b"\0")
    return digest.hexdigest()


class ProfileCheckpoint:
    """Passes only. Interrupted and failed sessions must run again."""
    def __init__(self, path, identity, names):
        self.path = path
        self.identity = identity
        self.names = set(names)
        self.passed = set()
        if path.exists():
            try:
                raw = path.read_bytes()
                digest, body = raw.split(b"\n", 1)
                if hashlib.sha256(body).hexdigest().encode() != digest:
                    return
                record = json.loads(body)
                if record["identity"] == identity:
                    passed = set(record["passed"])
                    if passed <= self.names:
                        self.passed = passed
            except (KeyError, TypeError, ValueError):
                pass  # A damaged or partial file is never evidence.

    def save(self):
        body = json.dumps(dict(identity=self.identity, passed=sorted(self.passed)),
                          ensure_ascii=False, separators=(",", ":")).encode("utf8")
        temp = self.path.with_suffix(f".{os.getpid()}.tmp")
        self.path.parent.mkdir(parents=True, exist_ok=True)
        temp.write_bytes(hashlib.sha256(body).hexdigest().encode() + b"\n" + body)
        temp.replace(self.path)


def prioritize_profiles(checks):
    """Exercise shared choice paths early without dropping or repeating a card."""
    first = {}
    windows = {}
    for name, spec in checks.items():
        # The zone and keyword windows include rare casts that also run the
        # normal face, target and payment checks during another resolution.
        if spec.get("event") in ("zone_windows", "keyword_choice"):
            windows[name] = spec
        route = tuple(spec.get(k) for k in ("kind", "event", "lane", "target"))
        first.setdefault(route, (name, spec))
    # Updating an existing dict key keeps its first position. A route sample
    # only determines order. Each name still needs its own successful session.
    return {**windows, **dict(first.values()), **checks}


def run_profiles(checks, verify, jobs, checkpoint=None):
    # Each profile owns a worker process and a temporary session directory.
    if not 1 <= jobs <= 8:
        raise ValueError("Expected 1 to 8 simultaneous sessions")
    if checkpoint is not None and checkpoint.names != set(checks):
        raise ValueError("Profile checkpoint does not match this catalog")
    def run(item):
        name, spec = item
        try:
            verify(name, spec)
        except Exception:
            return name, traceback.format_exc()
        return name, None
    progress = os.environ.get("MTGB_SA_PROFILE_PROGRESS")
    failures = []
    passed = checkpoint.passed if checkpoint is not None else set()
    pending = [(n, spec) for n, spec in checks.items() if n not in passed]
    if checkpoint is not None:
        print(f"Resuming {len(passed)} successful sessions, running {len(pending)}", flush=True)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for count, (name, failure) in enumerate(pool.map(run, pending), len(passed) + 1):
            if failure:
                failures.append((name, failure))
            else:
                passed.add(name)
            block = count % 100 == 0 or count == len(checks)
            if block and checkpoint is not None:
                checkpoint.save()
            if progress and (block or failure):
                row = dict(done=count, total=len(checks), failed=[n for n, _ in failures])
                if failure:
                    row["detail"] = failure
                with Path(progress).open("a", encoding="utf8") as log:
                    print(json.dumps(row), file=log)
    if passed | {n for n, _ in failures} != set(checks):
        raise ValueError("Missing profile results")
    return failures


def suite_paths(jobs=2):
    here = Path(__file__).resolve().parent
    # Check worker and printing hashes before the other tests start a session.
    # Keep the long catalog run on one lane while the other probes nested
    # casts, alternate faces, costs and public information before the rest.
    first = ["printing_smoke.py", "smoke.py", "dungeon_smoke.py", "cast_cost_smoke.py",
             "visible_state_smoke.py"]
    first.insert(2 if jobs > 1 else len(first), "pipeline_smoke.py")
    suites = [here / name for name in first]
    suites.extend(sorted(script for script in here.glob("*_smoke.py") if script.name not in first))
    return suites


def main():
    here = Path(__file__).resolve().parent
    default = here.parents[1] / "Assets/StreamingAssets/SaRuntime/mtgb-sa.exe"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", type=Path, default=os.environ.get("MTGB_SA_WORKER", default))
    parser.add_argument("--jobs", type=int, default=2, choices=range(1, 5),
                        help="Maximum concurrent independent suites after printing validation")
    parser.add_argument("--report", type=Path, help="Save results with worker and printing digests")
    args = parser.parse_args()
    worker = args.worker.resolve(strict=True)
    env = dict(os.environ, MTGB_SA_WORKER=str(worker))
    suites = suite_paths(jobs=args.jobs)

    def identity():
        return {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in (worker, worker.with_name("printings.tsv"))}

    def run(script):
        return subprocess.run([sys.executable, "-B", "-X", "utf8", str(script)], env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8",
                              errors="replace")

    initial = identity()
    results = {}

    def record(script, process):
        index = len(results) + 1
        print(f"[{index}/{len(suites)}] {script.name}", flush=True)
        print(process.stdout, end="", flush=True)
        results[script.name] = process.returncode

    record(suites[0], run(suites[0]))
    if not results[suites[0].name]:
        # Report short failures immediately, even while the profile run is busy.
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            running = {pool.submit(run, script): script for script in suites[1:]}
            for future in as_completed(running):
                record(running[future], future.result())
    failures = [name for name, status in results.items() if status]
    unchanged = initial == identity()
    passed = unchanged and len(results) == len(suites) and not failures
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(dict(passed=passed, unchanged=unchanged, sha256=initial,
            expected=len(suites), exit_codes=results), indent=2) + "\n", encoding="utf-8")
    if not passed:
        raise SystemExit("Runtime changed during validation" if not unchanged else f"Failed suites: {failures}")
    print(f"PASS {len(suites)} protocol suites on {worker}")


if __name__ == "__main__":
    main()
