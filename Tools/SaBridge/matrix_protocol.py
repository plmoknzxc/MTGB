"""Rehearse interactions only on an existing, checksum-bound SA worker."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re

from component_lab import BASE, decode, encode, require, sha
from quantity_plan import fields
from validate_runtime import run_profiles
from matrix_model import matches, UNITS


def modes(script):
    lines,defs,nodes,roots,extra=decode(script)
    if len(roots)!=1 or extra or not lines[roots[0]].startswith("A:SP$ Charm "):
        return
    d=fields(nodes[roots[0]])
    if set(d)!={"SP","Choices"}:
        return
    choices=[fields(defs[k]) for k in d["Choices"].split(",")]
    if all(x["DB"] in ("Destroy","DealDamage","PumpAll") and not set(x)-{
            "DB","ValidTgts","TgtPrompt","NumDmg","SpellDescription","ValidCards","NumAtt","NumDef"}
           for x in choices):
        return choices


def rehearse(name,task):
    from single166_checks import table, LAND, held, play, advance, permanent, target, seen
    from pipeline_smoke import pay
    choices,symbols,enemy,index=task
    with table({name:12,LAND:48},1,life=150,opponent={enemy or "Island":60}) as t:
        def quiet():
            return t.request["kind"]=="InputPassPriority" and t.view["stackCount"]==0
        for turn in range(1,49):
            advance(t,name,lambda:quiet() and t.view["phase"]=="MAIN1" and t.view["turn"]==turn
                    and t.seat==1+int(turn%2==0))
            if turn==2 and enemy:
                play(t,2,enemy)
                advance(t,name,quiet)
            if turn%2==0:
                continue
            if held(t,1,LAND):
                play(t,1,LAND)
            if turn>=3 and held(t,1,name) and len(t.own["battlefield"])>=len(symbols):
                break
        else:
            raise AssertionError("unable to prepare table")
        pay(t,symbols)
        key=target(held(t,1,name))
        if index is None:
            assert key not in t.options, ("unavailable action offered",name)
            t.choose(key,reject=True)
            return
        def snapshot():
            return [(p["handCount"],p["life"],p["manaPool"],p["battlefield"],p["graveyard"])
                    for p in (t.own,t.opp)]
        initial=snapshot()
        offered={"choice:"+str(j) for j,branch in enumerate(choices) if not branch.get("ValidTgts")
                 or enemy and any(matches(arm,(1,"battlefield",enemy)) for arm in branch["ValidTgts"].split(","))}
        chosen="choice:"+str(index)
        t.choose(key)
        assert t.request["kind"]=="dialog" and t.request["message"]=="选择一种模式"
        assert set(t.options)==offered|{"cancel"},(offered,t.options)
        assert all(re.search("[一-龥]",t.options[v]) for v in offered)
        previous=t.request["requestId"]
        t.choose("choice:999",reject=True)
        t.choose("cancel")
        assert quiet() and snapshot()==initial
        t.choose(key)
        t.choose(chosen,stale=previous,reject=True)
        t.choose(chosen)
        effect=choices[index]
        if "ValidTgts" in effect:
            goal=target(permanent(t.opp,enemy))
            assert t.request["kind"]=="InputSelectTargets" and goal in t.options
            t.choose("player:1",reject=True)
            t.choose(goal)
        seen(t,name,"spell")
        for v in t.frame["views"]:
            top=v["stackItems"][0]
            aims=[a["kind"]+":"+str(a["id"]) for a in top["targets"]]
            assert aims==([goal] if "ValidTgts" in effect else []),aims
        advance(t,name,quiet)
        assert name in t.own["graveyard"]
        if "ValidTgts" in effect:
            removed=effect["DB"]=="Destroy" or int(effect["NumDmg"])>=UNITS[enemy][2]
            assert (enemy in t.opp["graveyard"])==removed
            assert any(target(c)==goal for c in t.opp["battlefield"])!=removed


def tasks(name,script):
    options=modes(script)
    if not options:
        return
    cost=script.splitlines()[1][9:].split()
    symbols=[s for s in cost if not s.isdigit()]+["G"]*sum(int(s) for s in cost if s.isdigit())
    needs_target=any("ValidTgts" in x for x in options)
    for enemy in ((None,"Memnite","Ornithopter","Bone Saw") if needs_target else (None,)):
        legal=[i for i,x in enumerate(options) if not x.get("ValidTgts") or
               (enemy and any(matches(arm,(1,"battlefield",enemy)) for arm in x["ValidTgts"].split(",")))]
        for i in legal or [None]:
            yield options,symbols,enemy,i


def run(number,source,linux):
    require(not linux or os.name!="nt","run Linux checks inside WSL")
    batch=BASE/f"batch{number}"
    require((batch/"promoted.json").exists(),"expected an installed baseline")
    worker=Path(".tools/sa-check-current")/(f"linux{number}/mtgb-sa" if linux else f"worker{number}/mtgb-sa.exe")
    trial=batch/"trial.json"
    printing=worker.with_name("printings.tsv")
    inventory=batch/"cards.jsonl"
    ids={str(p):sha(p.read_bytes()) for p in (worker,printing,trial,inventory)}
    header,body=printing.read_bytes().split(b"\n",1)
    require(header.decode().lower().split("\t")==["sa5",ids[str(worker)],sha(body)],"worker mismatch")
    require(ids[str(inventory)]==json.loads((batch/"plan.json").read_bytes())["inventory_sha256"],"inventory mismatch")
    os.environ.update(MTGB_SA_WORKER=str(worker.resolve()),MTGB_SA_TRIAL=str(trial.resolve()))
    from pipeline_smoke import check
    scripts=json.loads(source.read_bytes())
    profiles=json.loads(trial.read_bytes())["checks"]
    probes={}
    replay={}
    for c in map(json.loads,inventory.read_bytes().splitlines()):
        if c["status"]!="active":
            continue
        name=c["name"]
        if name not in profiles:
            continue
        script=scripts[name]
        require(sha(script.encode())==c["script_sha256"],"wrong script")
        if "A:SP$ Charm" in script:
            for options,symbols,enemy,index in tasks(name,script):
                probes[name+" | "+str(enemy)+" | "+str(index)]=(name,(options,symbols,enemy,index))
        spec=profiles[name]
        if "A:SP$ Charm" in script or "AdditionalCost" in spec.get("triggerTexts",{}) or len(spec.get("costs",[]))>1:
            replay[name]=spec
    require(probes and replay,"no checks")
    bad=run_profiles(probes,lambda _,item:rehearse(*item),4)
    failed=run_profiles(replay,check,4)
    require(all(sha(Path(p).read_bytes())==digest for p,digest in ids.items()),"input changed")
    report=dict(scope="installed protocol only",inputs=ids,probes=list(probes),profiles=list(replay),
                failures=bad+failed)
    out=BASE/"automation"/f"baseline{number}"
    out.mkdir(parents=True,exist_ok=True)
    (out/("linux.json" if linux else "win.json")).write_bytes(encode(report))
    print("protocol",len(probes),len(replay),len(bad),len(failed))
    for key,err in (bad+failed)[:3]:
        print(key,err[-265:])
    if bad or failed:
        raise SystemExit(1)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline",type=int)
    p.add_argument("scripts",type=Path)
    p.add_argument("--linux",action="store_true")
    args=p.parse_args()
    run(args.baseline,args.scripts,args.linux)
