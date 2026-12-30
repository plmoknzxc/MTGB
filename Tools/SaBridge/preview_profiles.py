"""Fast diagnostic replay of new profiles and related controls. Cannot promote."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import time


def select(trial, plan, baseline):
    if (not plan.get("protocol_only") or trial["engine"] != baseline["engine"]
            or not baseline["cards"].items() <= trial["cards"].items()
            or trial["checks"].keys()!=trial["cards"].keys()):
        raise ValueError("Invalid trial identity")
    delta=trial["cards"].keys()-baseline["cards"].keys()
    chosen=set(plan["preview"])
    if (not delta or delta!=set(plan["additions"]) or not delta<=chosen<=trial["checks"].keys()
            or len(chosen)!=len(plan["preview"])):
        raise ValueError("Stale or incomplete preview plan")
    for name, previous in baseline["checks"].items():
        if previous!=trial["checks"][name]:
            chosen.add(name)
    return {name:trial["checks"][name] for name in sorted(chosen)}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--batch",type=int,required=True)
    p.add_argument("--jobs",type=int,default=3)
    p.add_argument("--linux",action="store_true")
    p.add_argument("--report-dir",type=Path,help="Write diagnostics separately from existing batch receipts")
    args=p.parse_args()
    if args.linux and os.name=="nt":
        p.error("Run --linux inside WSL Ubuntu with python3 and a Linux or relative preview path")
    base=Path(".tools/sa-plan")
    out=base/f"batch{args.batch}"
    previous=base/f"batch{args.batch-1}"
    worker=Path(".tools/sa-check-current")/(f"linux{args.batch}/mtgb-sa" if args.linux
                                          else f"worker{args.batch}/mtgb-sa.exe")
    trial, plan, old=out/"trial.json",out/"mechanic-plan.json",previous/"trial.json"
    table=worker.with_name("printings.tsv")
    paths=[worker,table,trial,plan,old]
    if os.environ.get("MTGB_SA_PROGRAM_PREVIEW"):
        paths.append(Path(os.environ["MTGB_SA_PROGRAM_PREVIEW"]))
    hashes=[digest(f) for f in paths]
    profiles=select(*(json.loads(f.read_bytes()) for f in (trial,plan,old)))
    header,body=table.read_bytes().split(b"\n",1)
    if header.decode().lower().split("\t")!=["sa5",hashes[0],hashlib.sha256(body).hexdigest()]:
        raise ValueError("Wrong printing table")
    if not profiles.keys() <= {r.split("\t")[1] for r in body.decode().splitlines()}:
        raise ValueError("Missing staged printing")
    os.environ.update(MTGB_SA_WORKER=str(worker.resolve()),MTGB_SA_TRIAL=str(trial.resolve()))
    from pipeline_smoke import check
    from validate_runtime import run_profiles
    started=time.monotonic()
    failures=run_profiles(profiles,check,args.jobs)
    if hashes!=[digest(f) for f in paths]:
        raise ValueError("Preview inputs changed")
    report=dict(scope="diagnostic_only",sha256=dict(zip(map(str,paths),hashes)),
                profiles=list(profiles),failures=failures,seconds=round(time.monotonic()-started,2))
    reports=args.report_dir or out
    reports.mkdir(exist_ok=True,parents=True)
    (reports/("preview-linux.json" if args.linux else "preview-win.json")).write_text(
        json.dumps(report,ensure_ascii=False,indent=2),encoding="utf8")
    print("Preview only",len(profiles),"profiles",report["seconds"],"seconds",len(failures),"failures")
    if failures:
        raise SystemExit(1)


if __name__=="__main__":
    main()
