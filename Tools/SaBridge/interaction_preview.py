"""Offline menu rehearsal. Produces only an isolated test catalog, never a shipping registry."""
import argparse
import json
from pathlib import Path
import re

import bulk_preview as bulk
from component_lab import BASE, encode, require, sha


def quote(text):
    require(not re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f]",text),"invalid string")
    return json.dumps(text,ensure_ascii=False)


def record(plan, script, zh):
    text = quote(plan["text"])
    require(sha(script.encode())==plan["script_sha256"], "script mismatch")
    require(zh and script.startswith("Name:"+plan["name"]+"\n"), "invalid identity")
    return ('Printing { copy_rules: '+text+', chain: Some(Chain { trigger_texts: &[], '
            'event: "matrix_cast", cost: "", target: "reviewed", ops: &[] }), self_trigger: '+text+
            ', aura: None, damage: "", activation: None, modal: None, removal: "", pump: None, token: None, '
            'name: '+quote(plan["name"])+', zh: '+quote(zh)+', script: '+quote(script)+
            ', target_text: '+text+', payment: '+text+', alternate: false, draw_activation: None, mana_risk: None },')


def selected(plans):
    require(plans and all(p["paths"] for p in plans), "empty interaction plan")
    require(len({p["name"] for p in plans}) == len(plans), "duplicate interaction plan")
    return plans


def prepare(number, source, root, cache):
    prior=BASE/"automation"/f"baseline{number}"
    folder=prior/"interaction"
    folder.mkdir(parents=True,exist_ok=True)
    inventory=(BASE/f"batch{number}"/"cards.jsonl").read_bytes()
    summary=bulk.load(prior/"bulk"/"summary.json")
    require(summary["scope"] == "preview_only", "invalid preview source")
    signature=summary["signature"]
    scripts,_=bulk.matrix.verified_sources(inventory,bulk.load(source))
    plans=(prior/"bulk"/"交互预演计划.jsonl").read_bytes()
    require(signature["inventory"]==sha(inventory) and summary["interaction_sha256"]==sha(plans),"stale cohort")
    templates=encode(bulk.matrix.token_archive(root,signature["engine"]))
    require(signature["tokens"]==sha(templates),"changed token archive")
    cohort=selected(list(map(json.loads,plans.splitlines())))
    tasks=bulk.compile_probes(cohort,scripts)
    require(tasks.keys()<=bulk.verified_cache(prior,signature),"rule evidence missing")
    candidates={c["name"]:c for c in map(json.loads,inventory.splitlines()) if c["status"]=="candidate"}
    lines=(cache/"mtgb-cards.rs").read_text(encoding="utf8").splitlines()
    require(lines[0]=="&[" and lines[-1]=="]","unexpected catalog")
    catalog={}
    for line in lines[1:-1]:
        token,=re.findall(r', name: ("(?:[^"\\]|\\.)*"), zh: ',line)
        name=json.loads(token)
        require(name not in catalog,"duplicate catalog name")
        catalog[name]=line
    for plan in cohort:
        name=plan["name"]
        require(name not in catalog and candidates[name]["script_sha256"]==plan["script_sha256"],"stale name "+name)
        keys,gaps=bulk.matrix_status(scripts[name])
        require(not gaps and encode(bulk.interaction_plan(scripts[name],keys))==encode(plan),
                "incomplete or changed interaction plan "+name)
        catalog[name]=record(plan,scripts[name],candidates[name]["zh"])
    files={"cards.rs":("&[\n"+"\n".join(catalog[n] for n in sorted(catalog))+"\n]\n").encode(),
           "cards.rs.faces":(cache/"mtgb-cards.rs.faces").read_bytes(),
           "tokens.json":templates,
           "requests.jsonl":b"".join(encode(t)+b"\n" for t,_,_ in tasks.values()),
           "expected.json":encode({k:(expected,name) for k,(_,expected,name) in tasks.items()})}
    for file,content in files.items():
        (folder/file).write_bytes(content)
    (folder/"inputs.json").write_bytes(encode(dict(scope="diagnostic_only",baseline=number,signature=signature,
        files={file:sha(content) for file,content in files.items()},names=[p["name"] for p in cohort])))
    print(len(cohort),"names",len(tasks),"paths")


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline",type=int)
    cli.add_argument("source",type=Path)
    cli.add_argument("root",type=Path)
    cli.add_argument("--cache",type=Path,default=Path(".tools/sa-check-current/build-cache"))
    a=cli.parse_args()
    prepare(a.baseline,a.source,a.root,a.cache)
