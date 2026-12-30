"""Exercise selected printings with the local SA worker. Use --plan for offline inventory."""
import argparse
import json
import os
from pathlib import Path
import sys
import time
import traceback

sys.dont_write_bytecode=True
GROUPS=("attraction","contraption","plane","phenomenon","scheme","vanguard","conspiracy","boundary")
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--worker",type=Path)
p.add_argument("--out",type=Path,help="new result JSONL; refuses overwrite")
p.add_argument("--group",choices=GROUPS,action="append")
p.add_argument("--key",action="append",help="exact printing or boundary case, repeatable")
p.add_argument("--first",action="store_true",help="one printing per name")
p.add_argument("--plan",action="store_true",help="validate input and report counts, without starting a worker")
p.add_argument("--shard",help="1-based job number and count, e.g. 1/3")
p.add_argument("--limit",type=int)
p.add_argument("--fail-fast",action="store_true")
p.add_argument("--verify", type=Path, nargs="+", help="aggregate disjoint full-run logs for this build")
args=p.parse_args()
if not __debug__:
    p.error("Python assertions must be enabled")
if not args.plan and (not args.worker or (not args.out and not args.verify)):
    p.error("provide both --worker and --out for actual matches")
if args.worker:
    os.environ["MTGB_SA_WORKER"]=str(args.worker.resolve())
import wire
import attractions
import modes


def inventory():
    for row in wire.ROWS:
        for physical in row["printings"][:1] if args.first else row["printings"]:
            yield row["kind"].lower(),physical
    for kind in attractions.DRIVER:
        for problem in ("short","duplicate","wrong-zone","too-many","zero","main","constructed","commander"):
            yield "boundary",kind+":"+problem
    yield "boundary","work-a-double"
    # Do not require the playable printing index just to count test cases.
    for case in ("short-plane","short-personal","duplicate-plane","excess-phenomena","short-scheme",
                 "three-schemes","two-bosses","two-vanguards","missing-agenda","extra-agenda",
                 "vanguard-in-plane","combined","vanguard-four","conspiracy-four"):
        yield "boundary",case


def run(group,physical,proof):
    if group=="boundary":
        if physical=="work-a-double":
            return attractions.work_a_double(proof)
        if physical.endswith((":constructed",":commander")):
            kind,battle=physical.split(":")
            return attractions.check(None,proof,four=battle=="commander",kind=kind)
        if ":" in physical:
            return attractions.bad_start(physical,proof)
        if physical=="combined":
            return modes.mixed(proof)
        if physical=="vanguard-four":
            return modes.vanguard(modes.physicals("Vanguard",1)[0],proof,seats=4)
        if physical=="conspiracy-four":
            return modes.conspiracy(wire.NAMES["Immediate Action"]["printings"][0],proof,seats=4)
        case,cfg,invalid=next(item for item in modes.cases() if item[0]==physical)
        with wire.launch(cfg,proof,invalid=invalid):
            return
    if group in ("attraction","contraption"):
        return attractions.check(physical,proof)
    if group in ("plane","phenomenon"):
        return modes.plane(physical,proof)
    return {"vanguard":modes.vanguard,"scheme":modes.scheme,"conspiracy":modes.conspiracy}[group](physical,proof)


def main():
    jobs=[(g,k) for g,k in inventory() if not args.group or g in args.group]
    if args.key:
        missing=set(args.key)-{k for _,k in jobs}
        if missing:
            p.error("unknown or filtered cases: "+repr(sorted(missing)))
        jobs=[(g,k) for g,k in jobs if k in args.key]
    if args.shard:
        i,n=map(int,args.shard.split("/"))
        if not 1<=i<=n:
            p.error("expected shard in 1..N")
        jobs=jobs[i-1::n]
    if args.limit is not None:
        jobs=jobs[:args.limit]
    assert jobs and len(jobs)==len(set(jobs))
    summary={g:sum(j==g for j,_ in jobs) for g in GROUPS}
    print(json.dumps(summary),flush=True)
    if args.plan:
        return 0
    binding=wire.load()
    binding["scripts"]={f.name:wire.sha(f) for f in map(Path,(__file__,wire.__file__,attractions.__file__,modes.__file__))}
    binding["helpers"]=wire.hashlib.sha256(json.dumps({p.name:wire.sha(p) for p in sorted(wire.BRIDGE.glob("*.py"))},sort_keys=True).encode()).hexdigest()
    if args.verify:
        if args.first or args.key or args.group or args.shard or args.limit is not None:
            p.error("verification needs the entire unfiltered manifest")
        expected=set(jobs)
        assert len(expected)==712 and len(wire.ROWS)==474 and len(wire.INDEX)==681
        for path in args.verify:
            with path.open(encoding="utf8") as source:
                for line in source:
                    r=json.loads(line)
                    item=r["group"],r["key"]
                    if item not in expected or not r.get("passed") or any(r.get(k)!=v for k,v in binding.items()):
                        raise ValueError(f"stale, duplicate or unsuccessful mode check {item}")
                    if item[0]!="boundary":
                        assert r["name"]==wire.INDEX[item[1]]["name"] and r["frames"]>0 and r["inputs"]
                    expected.remove(item)
        if expected:
            raise ValueError(f"{len(expected)} mode checks missing, including {min(expected)}")
        print("Verified 474 names, 681 printings, 31 boundaries", binding["worker"])
        return 0
    failures=0
    args.out.parent.mkdir(parents=True,exist_ok=True)
    with args.out.open("x",encoding="utf8") as out:
        for group,identity in jobs:
            proof=dict(binding,group=group,key=identity,name=wire.INDEX.get(identity,{}).get("name"))
            started=time.monotonic()
            try:
                run(group,identity,proof)
                proof["passed"]=True
            except Exception as exc:
                proof.update(passed=False,error=traceback.format_exc()[-2000:])
                failures+=1
                print("FAIL",identity,str(exc)[:200],proof.get("stderr","")[:180],flush=True)
            proof["elapsed"]=round(time.monotonic()-started,4)
            out.write(json.dumps(proof,ensure_ascii=False,separators=(",",":"))+"\n")
            out.flush()
            if args.fail_fast and failures:
                break
    print("failed",failures,flush=True)
    return int(bool(failures))


if __name__=="__main__":
    sys.exit(main())

