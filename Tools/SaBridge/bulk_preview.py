"""Plan complete cards first. This tool cannot install or promote any profile."""
import argparse
from collections import Counter, defaultdict
import csv
import json
import os
from pathlib import Path
import re
from tempfile import TemporaryDirectory
import time

import component_lab as lab
from component_lab import BASE, encode, require, sha
import validation_matrix as matrix
from review_groups import write_rows
from scenarios171 import preview_component


def load(p):
    return json.loads(p.read_bytes())


def preflight(script):
    """Exercise the actual source compiler and protocol compiler before running a single game."""
    plan = lab.original(lab.decode(script))
    plan["script"] = script
    data = dict(plan=plan, samples=list(lab.samples(plan)))
    entry = [sha(script.encode()), ["components:"+sha(encode(data))], lab.snapshot(data)]
    return entry, preview_component(script, entry)


def interaction(script):
    lines = script.splitlines()
    if any(l.startswith("A:SP$ Charm ") for l in lines):
        return "模式选择"
    if any(l.startswith(("K:AlternateAdditionalCost:", "S:Mode$ RaiseCost ")) or
           " | Cost$ " in l for l in lines):
        return "额外费用"
    if any(l.startswith("T:") for l in lines):
        return "触发顺序"
    if "TargetMax$" in script or "TargetMin$" in script or script.count("ValidTgts$")>1:
        return "多目标"
    if "TgtZone$" in script or "Origin$ Graveyard" in script:
        return "跨区域目标"
    return "其他数值与结算"


def matrix_status(script):
    """Recreate every path id. An early success or missing continuation never completes a card."""
    name=script.splitlines()[0][5:]
    fingerprint=sha(script.encode())
    covered=set()
    gaps=set()
    try:
        # Event streams exercise triggers on a permanent already in play. They never
        # activate a separate ability, even if its cost is visible in the same script.
        if any(l.startswith("A:AB$") for l in script.splitlines()):
            gaps.add("触发场景未验证独立启动异能")
        for route,why,pair in matrix.proposals(name,script):
            if not pair:
                gaps.add(why)
                continue
            key=sha(encode([fingerprint,*pair]))
            covered.add(key)
    except (KeyError,ValueError) as exc:
        gaps.add(str(exc))
    if not covered and not gaps:
        gaps.add("无场景")
    return covered, gaps


def compile_probes(plans, scripts):
    """Check all siblings in one native call. Keep failures at card level and out of the release gate."""
    tasks = {}
    for plan in plans:
        name = plan["name"]
        script = scripts[name]
        require(sha(script.encode()) == plan["script_sha256"], "changed script")
        for _, _, pair in matrix.proposals(name, script):
            require(pair, "missing alternative")
            s, expected = pair
            key = sha(encode([plan["script_sha256"], s, expected]))
            require(key in plan["paths"], "unplanned alternative")
            tasks[key] = (dict(id=key, script=script, scenario=s), expected, name)
    require(sum(len(p["paths"]) for p in plans) == len(tasks) > 0, "incomplete probe")
    return tasks


def probe_plans(plans, scripts, runner, folder):
    import subprocess
    tasks = compile_probes(plans, scripts)
    path = folder/"probes.jsonl"
    path.write_bytes(b"".join(encode(t)+b"\n" for t, _, _ in tasks.values()))
    output = subprocess.run([runner,path], capture_output=True, check=True, timeout=240)
    return assess(tasks, list(map(json.loads, output.stdout.splitlines())))


def assess(tasks, records):
    require(list(tasks) == [item["id"] for item in records], "missing or reordered probes")
    errors = defaultdict(dict)
    for item in records:
        key = item["id"]
        _, expected, name = tasks[key]
        error = str(item["error"] or "unknown failure") if "error" in item else matrix.difference(
            json.loads(encode(expected)), item["actual"])
        if error:
            errors[name][key] = error
    return errors


def verified_cache(folder, signature):
    path=folder/"checks.json"
    cache=load(path) if path.exists() else {}
    good=set()
    if cache.get("scope")=="diagnostic_only" and cache.get("signature")==signature:
        good.update(cache["ok"])
    local=folder/"bulk"/"probe-evidence.json"
    if local.is_file():
        proof=load(local)
        if proof.get("scope")=="diagnostic_only" and proof.get("signature")==signature:
            good.update(proof["ok"])
            good.difference_update(proof["failed"])
    return good


def recipe(script):
    """Group by the necessary work, without equating different card identities."""
    roots=[line for line in script.splitlines() if line.startswith(("A:","T:","K:","R:","S:"))]
    if len(roots)!=1:
        return "复合或其他入口"
    return roots[0].split(" | ")[0].split(":",2)[0]+":"+roots[0].split(" | ")[0].split(":")[1].split("$ ")[-1]


def interaction_plan(script, covered):
    """Keep entire groups (including empty choices), alternatives and negative probes together."""
    from modular import localized
    name = script.splitlines()[0][5:]
    fingerprint = sha(script.encode())
    text = localized()[name].replace(r"\n", "\n").strip()
    require(re.search("[一-龥]", text), "缺少中文规则")
    choices = []
    labels = []
    needs = set()
    for line in script.splitlines():
        if line.startswith("A:SP$ Charm "):
            choices = matrix.fields(line[2:])["Choices"].split(",")
            labels = [v.strip()[1:].strip() for v in text.splitlines() if v.strip().startswith("•")]
            require(len(labels) == len(choices) and all(re.search("[一-龥]", v) for v in labels),
                    "中文模式数量或内容不匹配")
            needs.add("模式选择")
        if line.startswith("T:"):
            needs.add("触发顺序")
        if line.startswith(("K:AlternateAdditionalCost:", "S:Mode$ RaiseCost ")) or " | Cost$ " in line:
            needs.add("额外费用")
        if "TargetMin$" in line or "TargetMax$" in line:
            needs.add("多目标")
        if line.startswith("ManaCost:") and "X" in line:
            needs.add("X费用")
    paths = {}
    seen = set()
    for route, effect, pair in matrix.proposals(name, script):
        require(pair, "分支未覆盖")
        s, expected = pair
        key = sha(encode([fingerprint, s, expected]))
        require(key in covered, "缺少路径证据")
        seen.update(s["modes"])
        if len(s["targets"]) > 1 or any(len(g) != 1 for g in s["targets"]):
            needs.add("多目标")
        if any(zone not in ("player", "battlefield") for group in s["targets"] for _, zone, _ in group):
            needs.add("跨区域目标")
        if {"additional", "price", "payLife"} & s.keys():
            needs.add("额外费用")
        if "expr" in s:
            needs.add("动态数值")
        # Never merge two scenarios by shape. The id includes the complete fixture and expected state.
        paths[key] = dict(route=route, effect=effect, inputs={k: s[k] for k in
            ("modes", "targets", "reject", "x", "mana", "price", "additional", "payLife",
             "expr", "events", "body", "automatic", "expiry", "late") if k in s})
    require(seen == set(range(len(choices))) and paths.keys() == covered and paths, "分支证据不一致")
    return dict(name=name, script_sha256=fingerprint, text=text, choices=choices, labels=labels,
                needs=sorted(needs or {"其他数值与结算"}), paths=paths)


def bundles(plans, rows):
    """Count whole names for combinations, never add overlapping tallies."""
    from itertools import combinations
    types = sorted({v for p in plans for v in p["needs"]})
    for size in range(1, min(len(types), 4) + 1):
        for combination in combinations(types, size):
            batch = [p for p in plans if set(p["needs"]).issubset(combination)]
            if not batch or {k for p in batch for k in p["needs"]} != set(combination):
                continue
            yield dict(类别数=size, 交互组合=" + ".join(combination), 涉及整牌=len(batch),
                       候选印刷=sum(rows[p["name"]]["候选印刷"] for p in batch),
                       路径=sum(len(p["paths"]) for p in batch))


def plan_cards(cards, scripts, accepted, plans):
    rows={}
    specs={}
    for c in cards:
        name=c["name"]
        if c["status"]=="active":
            continue
        require(name not in rows,"duplicate inventory entry "+name)
        row=rows[name]=dict(英文名=name,中文名=c["zh"],候选印刷=sum(
            value=="outside_batch" for value in c["prints"].values()),状态="另行核查",
            交互="",入口="",通过场景=0,缺口="",编译原因="",指纹=c["script_sha256"])
        if c["status"]!="candidate":
            row["缺口"]=c["status"]
            continue
        script=scripts[name]
        require(row["候选印刷"] and script.splitlines()[0]=="Name:"+name
                and sha(script.encode())==row["指纹"],"candidate identity "+name)
        row.update(交互=interaction(script),入口=recipe(script))
        if not c["zh"] or c["probe"]!="loaded":
            row["缺口"]="缺中文名或加载证据"
            continue
        try:
            entry,spec=preflight(script)
        except (ValueError,KeyError) as exc:
            row["编译原因"]=str(exc)
        else:
            specs[name]=(entry,spec)
            row["状态"]="预检通过"
            continue
        # A diagnostic plan never qualifies a card for admission.
        if matrix.in_scope(script):
            covered,gaps=matrix_status(script)
            row["通过场景"]=len(covered & accepted)
            row["缺口"]=" / ".join(sorted(gaps))
            if covered and not gaps:
                try:
                    draft=interaction_plan(script,covered)
                except (ValueError,KeyError) as exc:
                    row.update(状态="交互计划不完整",缺口=str(exc))
                else:
                    plans.append(draft)
                    status="矩阵有证据，待整牌适配" if covered <= accepted else "可生成整套场景，待引擎验证"
                    row.update(状态=status,交互=" + ".join(draft["needs"]))
            elif covered:
                row["状态"]="仅部分场景有证据" if covered & accepted else "场景不完整，跳过送测"
            else:
                row["状态"]="待扩展"
        else:
            row["状态"]="待扩展"
    return rows,specs


def check_selected(cards,scripts,specs,folder,runner,signature,previous):
    selected=[c for c in cards if c["name"] in specs]
    parents,cases=lab.compile_all(selected,scripts)
    require(parents.keys()==specs.keys(),"selected card mismatch")
    for n,(entry,_) in specs.items():
        key=parents[n]["complete"]
        require(key in cases and entry[1]==["components:"+key] and
                lab.snapshot(cases[key])==entry[2],"incomplete or stale plan "+n)
    results=lab.execute(runner,folder,cases,signature,previous)
    lab.compose_cases.verify_controls(folder,runner,cases,results,encode)
    passed={}
    failed={}
    for name,row in parents.items():
        keys={row["complete"],*row["real"],*(v["id"] for v in row["links"])}
        errors=[results[k]["error"] for k in sorted(keys) if results[k]["error"] is not None]
        if errors:
            failed[name]=" / ".join(errors)
        else:
            passed[name]=specs[name][0]
    return passed,failed,len(cases)


def check_preview(number,passed,specs,proof_dir=None):
    """Only count exact dual-platform previews, never a mixture of two runs."""
    from preview_profiles import select
    out=BASE/f"batch{number+1}"
    old=BASE/f"batch{number}"/"trial.json"
    trial,plan=out/"trial.json",out/"mechanic-plan.json"
    preview=BASE/f"wave{number+1}"/"component-lab"/"staged.json"
    require(not (out/"promoted.json").exists(),"expected a preview")
    proposed=load(trial)
    expected=select(proposed,load(plan),load(old))
    require(load(preview)==passed and set(load(plan)["additions"])==passed.keys(),"preview cohort changed")
    require(all(proposed["checks"][n]==specs[n][1] and proposed["cards"][n]==passed[n][0] for n in passed),
            "changed preview profiles")
    for system in ("win","linux"):
        folder=Path(".tools/sa-check-current")/(("worker" if system=="win" else "linux")+str(number+1))
        exe=folder/("mtgb-sa.exe" if system=="win" else "mtgb-sa")
        files=[trial,plan,old,preview,exe,folder/"printings.tsv"]
        proof=load((proof_dir or out)/f"preview-{system}.json")
        require(proof["scope"]=="diagnostic_only" and proof["failures"]==[]
                and proof["profiles"]==list(expected),"incomplete preview "+system)
        stamps={Path(k).resolve():v for k,v in proof["sha256"].items()}
        require(stamps=={p.resolve():sha(p.read_bytes()) for p in files},"preview inputs changed "+system)
    return len(expected)


def write_report(out,rows,summary,plans):
    combinations=sorted(bundles([p for p in plans if rows[p["name"]]["状态"]=="矩阵有证据，待整牌适配"],rows),key=lambda r:(r["类别数"],-r["涉及整牌"],r["交互组合"]))
    with (out/"组合收益.csv").open("w",encoding="utf-8-sig",newline="") as f:
        table=csv.DictWriter(f,["类别数","交互组合","涉及整牌","候选印刷","路径"])
        table.writeheader()
        table.writerows(combinations)
    write_rows(out/"候选去向.csv",list(rows.values()))
    buckets=defaultdict(list)
    for r in rows.values():
        if r["状态"]=="矩阵有证据，待整牌适配":
            buckets[r["交互"]].append(r)
    ranking=[dict(交互=k,牌名=len(values),候选印刷=sum(r["候选印刷"] for r in values),
                  样例=" / ".join(r["英文名"] for r in values[:4]))
             for k,values in sorted(buckets.items(),key=lambda item:(-len(item[1]),item[0]))]
    with (out/"整牌适配优先级.csv").open("w",encoding="utf-8-sig",newline="") as f:
        table=csv.DictWriter(f,["交互","牌名","候选印刷","样例"])
        table.writeheader()
        table.writerows(ranking)
    summary.update(by_status=Counter(r["状态"] for r in rows.values()),priorities=ranking)
    (out/"summary.json").write_bytes(encode(summary))
    print(json.dumps({k:v for k,v in summary.items() if k not in ("priorities","signature")},ensure_ascii=False))


def run(number,source,runner,root,minimum,verify_preview,fresh=False,proof_dir=None,probe=False):
    require(minimum>=1,"minimum must be positive")
    require(not os.environ.get("MTGB_SA_PROGRAM_PREVIEW") and not os.environ.get("MTGB_SA_TRIAL"),
            "invoke the planner without a preview or trial overlay")
    started=time.monotonic()
    batch=BASE/f"batch{number}"
    prior=BASE/"automation"/f"baseline{number}"
    out=prior/"bulk"
    out.mkdir(exist_ok=True,parents=True)
    inventory=(batch/"cards.jsonl").read_bytes()
    plan=load(batch/"plan.json")
    require(plan["tests_run"] and sha(inventory)==plan["inventory_sha256"],"stale inventory")
    require((batch/"promoted.json").exists() and (batch/"trial.json").read_bytes()==
            (lab.HERE/"approved_keywords.json").read_bytes(),"not the installed baseline")
    scripts,counts=matrix.verified_sources(inventory,load(source))
    require(counts==plan["status"],"inventory count mismatch")
    cards=list(map(json.loads,inventory.splitlines()))
    templates=encode(matrix.token_archive(root,plan["engine"]))
    signature=dict(runner=sha(runner.read_bytes()),engine=plan["engine"],
                   inventory=sha(inventory),tokens=sha(templates))
    accepted=verified_cache(prior,signature)
    plans=[]
    rows,specs=plan_cards(cards,scripts,accepted,plans)
    require(len(rows)==len(cards)-counts["active"],"inventory lost")
    summary=dict(scope="preview_only",signature=signature,candidates=counts["candidate"],
                 compatible=len(specs),minimum=minimum,submitted=0,passed=0,installed=0,
                 available_matrix_ids=len(accepted),planning_seconds=round(time.monotonic()-started,2))
    data=b"".join(encode(p)+b"\n" for p in plans)
    (out/"交互预演计划.jsonl").write_bytes(data)
    summary.update(interaction_plans=len(plans),interaction_paths=sum(len(p["paths"]) for p in plans),
                   interaction_sha256=sha(data))
    if len(specs)<minimum:
        summary["deferred_small_cohort"]=True
        write_report(out,rows,summary,plans)
        return 2
    old=os.environ.get("MTGB_SA_DIAGNOSTIC_TOKENS")
    with TemporaryDirectory(dir=out) as tmp:
        table=Path(tmp).resolve()/"tokens.json"
        table.write_bytes(templates)
        os.environ["MTGB_SA_DIAGNOSTIC_TOKENS"]=str(table)
        try:
            if probe and plans:
                errors=probe_plans(plans,scripts,runner,Path(tmp))
                bad={key for issues in errors.values() for key in issues}
                ok={key for p in plans for key in p["paths"]}-bad
                proof=dict(scope="diagnostic_only",signature=signature,ok=sorted(ok),failed=sorted(bad))
                tmp_proof=Path(tmp)/"probe-evidence.json"
                tmp_proof.write_bytes(encode(proof))
                require(sha(runner.read_bytes())==signature["runner"],"runner changed")
                tmp_proof.replace(out/"probe-evidence.json")
                summary.update(probed_names=len(plans),probe_failures=dict(errors))
                for p in plans:
                    n=p["name"]
                    rows[n]["通过场景"]=len(p["paths"])-len(errors.get(n,{}))
                    if n in errors:
                        rows[n].update(状态="矩阵复跑失败",缺口=" / ".join(errors[n].values()))
                    else:
                        rows[n]["状态"]="矩阵有证据，待整牌适配"
            results=Path(tmp) if fresh else out
            passed,failed,total=check_selected(cards,scripts,specs,results,runner,signature,
                                                None if fresh else prior/"components"/"results.json")
            if fresh:
                (results/"results.json").replace(out/"results.json")
            summary.update(native_fresh=fresh,results_sha256=sha((out/"results.json").read_bytes()))
        finally:
            if old is None:
                os.environ.pop("MTGB_SA_DIAGNOSTIC_TOKENS",None)
            else:
                os.environ["MTGB_SA_DIAGNOSTIC_TOKENS"]=old
    require(sha(runner.read_bytes())==signature["runner"],"runner changed")
    require(len(passed)+len(failed)==len(specs),"missing result")
    for n,why in failed.items():
        rows[n].update(状态="整牌或关联组件未通过",缺口=why)
    for n in passed:
        rows[n]["状态"]="整牌通过，待双端"
    summary.update(submitted=len(specs),plans=total,passed=len(passed),
                   printings=sum(rows[n]["候选印刷"] for n in passed))
    if verify_preview or proof_dir:
        summary["preview_profiles"]=check_preview(number,passed,specs,proof_dir)
        summary["preview_matching_names"]=len(passed)
        summary["preview_source"]=str(proof_dir or BASE/f"batch{number+1}")
        for n in passed:
            rows[n]["状态"]="整牌通过，已核对双端预演"
    summary["seconds"]=round(time.monotonic()-started,2)
    write_report(out,rows,summary,plans)
    return 1 if failed or summary.get("probe_failures") else 0


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline",type=int)
    p.add_argument("scripts",type=Path)
    p.add_argument("runner",type=Path)
    p.add_argument("--source-root",type=Path,required=True)
    p.add_argument("--minimum",type=int,default=1,help="Do not run native probes below this many complete profiles")
    p.add_argument("--verify-preview",action="store_true",help="Require exact receipts for a prior staged trial")
    p.add_argument("--fresh",action="store_true",help="Ignore native whole-card result caches")
    p.add_argument("--proof-dir",type=Path,help="Require matching staged receipts from this directory")
    p.add_argument("--probe-plans",action="store_true",help="Rehearse complete diagnostic plans separately")
    a=p.parse_args()
    raise SystemExit(run(a.baseline,a.scripts,a.runner.resolve(),a.source_root,a.minimum,
                         a.verify_preview,a.fresh,a.proof_dir,a.probe_plans))
