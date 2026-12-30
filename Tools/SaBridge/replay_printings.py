"""Exercise new physical printing keys against a staged SA worker, one at a time."""
import argparse
import hashlib
import json
import os
from pathlib import Path


def replay(enabled, checks, worker, keys, check):
    catalog = dict(line.split("\t") for line in
                   worker.with_name("printings.tsv").read_text(encoding="utf8").splitlines()[1:])
    passed = {}
    for key, name in sorted(enabled.items()):
        if catalog.get(key) != name or name not in checks:
            raise ValueError(f"Unknown new printing {key} for {name}")
        # Smoke helpers share one name -> printing map. Never change it concurrently.
        old = keys[name]
        try:
            keys[name] = key
            spec = checks[name]
            # A table profile normally exercises every variant. Here the caller
            # already dispatches one physical key per job.
            if spec.get("kind") == "Entry" and 34464 <= spec.get("fixture", 0) < 34662:
                spec = dict(spec, replay_printing=key)
            check(name, spec)
            passed[key] = name
        finally:
            keys[name] = old
    return dict(worker=hashlib.sha256(worker.read_bytes()).hexdigest(), passed=passed)


def verify_faces(worker, entries):
    """One homogeneous main deck per seat, including two versions of the same name."""
    import subprocess
    import tempfile
    from printing_smoke import deck
    a, b = entries[0], entries[-1]
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp)/"start.json"
        path.write_text(json.dumps(dict(session="print", seed=819, startingLife=20,
            firstPlayerSeat=1, aiSeat=0, aiSeats=[], decks=[deck({key:60}) for key,_ in (a,b)])),encoding="utf8")
        result = subprocess.run([worker.resolve(), path], cwd=temp, input=b"", stdout=subprocess.PIPE,
                                check=True, timeout=15)
    first = json.loads(result.stdout.splitlines()[0])
    if first["request"]["kind"] != "InputMulligan" or len(first["views"]) != 2:
        raise ValueError("Unexpected printing session")
    for seat, (key,name) in enumerate((a,b),1):
        view=first["views"][seat-1]
        hand=view["players"][seat-1]["hand"]
        if (view["seat"] != seat or view["players"][2-seat]["hand"] or len(hand)!=7 or
            any((c["ownerSeat"],c["printingKey"],c["name"],c["zone"]) !=
                (seat,key,name,"Hand") for c in hand)):
            raise ValueError(f"Wrong printing in opening hands: {key}")


def _partition(args):
    # Each process imports its own KEYS. Helpers can read keys for cards other
    # than the one under test, so even disjoint names cannot share a map.
    worker, subset, specs = args
    from pipeline_smoke import KEYS, check
    return replay(subset, specs, worker, KEYS, check)


def replay_parallel(enabled, checks, worker, jobs):
    from concurrent.futures import ProcessPoolExecutor
    digest = hashlib.sha256(worker.read_bytes()).hexdigest()
    passed = {}
    items = sorted(enabled.items())
    chunks = [dict(items[i::jobs]) for i in range(min(jobs, len(items)))]
    args = [(worker, part, {n:checks[n] for n in set(part.values())}) for part in chunks]
    with ProcessPoolExecutor(max_workers=jobs) as pool:
        for part, report in zip(chunks, pool.map(_partition, args)):
            if report != dict(worker=digest, passed=part):
                raise ValueError("Incomplete or stale replay partition")
            passed.update(report["passed"])
    if passed != enabled or hashlib.sha256(worker.read_bytes()).hexdigest() != digest:
        raise ValueError("Printing replay changed during verification")
    return dict(worker=digest, passed=passed)


def grouped(enabled, trial, worker, keys, check, jobs=1):
    # Reuse only within this invocation on this exact worker. Never combine names,
    # even if they share an Oracle text or a verification fixture.
    from collections import defaultdict
    from reprints import BATCHES
    checks=trial["checks"]
    by_name=defaultdict(list)
    # Legacy cards have catalog-level tests but predate per-card smoke profiles.
    # Only exact aliases with pinned scripts can use opening-hand evidence alone.
    legacy = {(key, name): batch.legacy_scripts[name]
              for batch in BATCHES.values() for key, name in batch.extra.items()
              if name in batch.legacy_scripts}
    legacy_scripts = {}
    extra=[]
    for key,name in sorted(enabled.items()):
        if (key, name) in legacy and name not in trial["cards"] and name not in checks:
            legacy_scripts[name] = legacy[key, name]
            extra.append((key, name))
            continue
        if not trial["cards"].get(name):
            raise ValueError(f"Missing script hash: {name}")
        by_name[name].append(key)
    full={}
    for name, variants in by_name.items():
        spec=checks[name]
        # These single-front families use the shared KEYS resolver. Keep special
        # layouts and bespoke profiles on the exhaustive path.
        if spec.get("event") in ("range_spell","search_wave") and not spec.get("landFace"):
            full[variants[0]]=name
            extra.extend((k,name) for k in variants[1:])
        else:
            full.update(dict.fromkeys(variants,name))
    proof=(replay(full, checks, worker, keys, check) if jobs == 1 or not full else
           replay_parallel(full, checks, worker, jobs))
    # Reviewed art IDs must also round-trip as opening cards. Use both seats
    # so a reverse art cannot silently collapse to the front or another edition.
    identities = dict(extra)
    for batch in BATCHES.values():
        identities.update((k, full[k]) for k in batch.extra if k in full)
    pairs = sorted(identities.items(), key=lambda item: (item[1], item[0]))
    for offset in range(0,len(pairs),2):
        verify_faces(worker,pairs[offset:offset+2])
    if hashlib.sha256(worker.read_bytes()).hexdigest()!=proof["worker"]:
        raise ValueError("Worker changed during printing tests")
    catalog=dict(line.split("\t") for line in worker.with_name("printings.tsv").read_text(encoding="utf8").splitlines()[1:])
    if not enabled.items() <= catalog.items():
        raise ValueError("Mismatched printing identity")
    proof["passed"].update(extra)
    print("Full effects",len(full),"opening hand identities",len(identities))
    scope = dict(effects=full,identities=identities,scripts={n:trial["cards"][n] for n in by_name},
                 worker=proof["worker"])
    if legacy_scripts:
        scope["legacy_scripts"] = legacy_scripts
    return proof,scope


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for arg in ("worker", "trial", "delta", "output"):
        cli.add_argument("--"+arg, type=Path, required=True)
    cli.add_argument("--jobs", type=int, choices=range(1,5), default=1)
    args = cli.parse_args()
    os.environ["MTGB_SA_WORKER"] = str(args.worker.resolve())
    os.environ["MTGB_SA_TRIAL"] = str(args.trial.resolve())
    from pipeline_smoke import KEYS, check
    result, detail = grouped(json.loads(args.delta.read_bytes()), json.loads(args.trial.read_bytes()),
                             args.worker, KEYS, check, args.jobs)
    args.output.with_suffix(".scope.json").write_text(json.dumps(detail,indent=2),encoding="utf8")
    args.output.write_text(json.dumps(result, indent=2), encoding="utf8")
    print("Checked", len(result["passed"]), "printings")
