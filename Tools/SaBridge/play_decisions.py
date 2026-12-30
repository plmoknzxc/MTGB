"""Full Unity decision replay for the frozen baseline 183 sample. No registry writes."""
import argparse
import csv
import json
import re
import subprocess
from collections import Counter

import play_choices as pc
from play_choices import play, require, encode, sha

ROOT=pc.BASE/"automation/baseline183/play/decisions"
KINDS={"option","number","cards","order","arrange"}


def prepare(folder):
    previous=folder.parent/"choices"
    for sub in ("","miss"):
        origin=previous/sub
        dest=folder/sub
        dest.mkdir(parents=True,exist_ok=True)
        for f in ("cases.jsonl","reference.json","tokens.json"):
            (dest/f).write_bytes((origin/f).read_bytes())
    # The vehicle is a legal Dig hit, not another candidate or an admission.
    inventory=(pc.BASE/"batch183/cards.jsonl").read_bytes()
    title="Atmospheric Greenhouse"
    info,=[r for r in map(json.loads,inventory.splitlines()) if r["name"]==title]
    script,=[s for s in pc.bulk.load(folder/"reference.json") if s.startswith("Name:"+title+"\n")]
    require(pc.sha(script.encode())==info["script_sha256"] and "EOE/171" in info["prints"],"changed fixture")
    rules=play.localized()[title].replace(r"\n","\n").strip()
    line=play.preview.record(dict(info,text=rules),script,info["zh"])
    lines=(previous/"cards.rs").read_text(encoding="utf8").splitlines()
    cards=lines[1:-1]+[line]
    cards.sort(key=lambda line:json.loads(re.findall(r', name: ("(?:[^"\\]|\\.)*"), zh: ',line)[0]))
    (folder/"cards.rs").write_bytes(("&[\n"+"\n".join(cards)+"\n]\n").encode())
    (folder/"cards.rs.faces").write_bytes((previous/"cards.rs.faces").read_bytes())
    (folder/"printings.tsv").write_bytes((previous/"printings.tsv").read_bytes()+b"EOE/171\tAtmospheric Greenhouse\n")


def traces(folder, generate=False):
    original=folder.parent
    require(sha((original/"cases.jsonl").read_bytes())==pc.FROZEN,"wrong original sample")
    prior=pc.bulk.load(original/"choices"/"summary.json")["assisted"]
    require(len(prior)==111,"wrong followup cohort")
    cases=play.read_rows(original,"cases.jsonl")[:500]
    normal=[pc.fixture(c) for c in cases]
    misses=[dict(c,miss=True) for c in cases if c["seq"] in pc.DIG]
    frames=[]
    parts=[]
    for path,sample in ((folder,normal),(folder/"miss",misses)):
        require(sample==play.read_rows(path,"cases.jsonl"),"fixture identity changed")
        if generate:
            run=subprocess.run([folder/"play.exe",path,"decision_frames"],check=True,
                               stdout=subprocess.PIPE,timeout=420)
            (path/"trace.jsonl").write_bytes(run.stdout)
        rows=play.read_rows(path,"trace.jsonl")
        steps=pc.project(sample,rows,complete=True)
        previous=play.read_rows(original/"choices"/path.relative_to(folder),"trace.jsonl")
        require(play.identity(previous)==play.identity(rows),"missing baseline")
        for old,new in zip(previous,rows):
            a,b=old["result"],new["result"]
            require(a["human"]==b["human"] and a["ai"]==b["ai"],"end state changed "+new["name"])
            if path==folder:
                stages=[v for v in b["steps"] if v["operation"] in KINDS]
                require(len(stages)>=len(a["assisted"]) and bool(stages)==(new["name"] in prior),
                        "missing or unexpected followup "+new["name"])
        frames.extend(steps)
        parts.append((path,sample,rows,steps))
    require(len({f["seq"] for f in frames})==len(frames),"overlapping request ids")
    return parts,frames


def collect(folder,bind=False):
    parts,frames=traces(folder)
    require(frames==play.read_rows(folder,"frames.jsonl"),"changed projection")
    require((folder/"unity.jsonl").stat().st_mtime_ns>=(folder/"frames.jsonl").stat().st_mtime_ns,
            "rerun Unity for these frames")
    replies=play.read_rows(folder,"unity.jsonl")
    require(len(replies)==len(frames),"incomplete UI pass")
    start=0
    for path,_,_,steps in parts:
        stop=start+len(steps)
        clicks=pc.receipts(steps,replies[start:stop])
        if bind:
            (path/"clicks.json").write_bytes(encode(clicks))
        require(pc.bulk.load(path/"clicks.json")==clicks,"replies changed")
        start=stop
    return parts


def report(folder):
    parts=collect(folder)
    for system in ("win","wsl"):
        pc.replay(folder,system,True)
    for path,sample,rows,steps in parts:
        actual=subprocess.run([folder/"play.exe",path,"decision_frames"],check=True,
                              timeout=420,stdout=subprocess.PIPE)
        expected=list(map(json.loads,actual.stdout.splitlines()))
        require(expected==rows,"changed menus")
        receipts=pc.bulk.load(path/"clicks.json")
        for r in expected:
            r["result"]["steps"]=receipts[r["name"]]
        for system in ("win","wsl"):
            require(expected==play.read_rows(path,system+".jsonl"),"replay mismatch "+system)
    _,cases,rows,steps=parts[0]
    checks=pc.review_retests(cases,rows)
    counts=Counter(f["result"]["operation"] for f in steps)
    prior=pc.bulk.load(folder.parent/"choices"/"summary.json")["assisted"]
    require(len(checks)==32 and counts["cast"]==500 and all(counts[k] for k in KINDS),
            "incomplete coverage")
    summary=dict(scope="entry_decision_replay",sample=pc.FROZEN,cases=len(cases),
                 unity=counts,followup_names=len(prior),assisted=0,
                 miss_events=len(parts[1][3]),extra_checks=checks,installed=0,inputs=pc.inputs(folder))
    with (folder/"逐牌操作.csv").open("w",encoding="utf-8-sig",newline="") as file:
        w=csv.writer(file)
        w.writerow(["序号","牌名","英文名","印刷","原代答步骤","施放","目标","模式","选项","数字","选牌","排序","占卜或刺探","双端回放","专项断言"])
        for c,r in zip(cases,rows):
            actions=Counter(v["operation"] for v in r["result"]["steps"])
            w.writerow([c["seq"],c["zh"],c["name"],c["key"],"、".join(prior.get(c["name"],[])),
                        *(actions[k] for k in "cast target mode option number cards order arrange".split()),
                        "通过",checks.get(c["seq"],"")])
    (folder/"summary.json").write_bytes(encode(summary))
    print(len(cases),counts,"miss",summary["miss_events"],"assisted=0")


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage",choices="prepare build linux frames bind win wsl report verify".split())
    stage=parser.parse_args().stage
    if stage=="prepare":
        prepare(ROOT)
    elif stage in ("build","linux"):
        play.build(ROOT,stage=="linux")
    elif stage=="frames":
        _,frames=traces(ROOT,True)
        (ROOT/"frames.jsonl").write_bytes(b"".join(encode(f)+b"\n" for f in frames))
    else:
        collect(ROOT,stage in ("bind","verify"))
        for system in ("win","wsl"):
            if stage in (system,"verify"):
                pc.replay(ROOT,system)
        if stage in ("report","verify"):
            report(ROOT)


if __name__=="__main__":
    main()
