"""Cross-check a frozen quantity cohort with both seat orders and a fresh seed."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import review_interactions
from review_groups import read_rows, write_rows
from review_matrix import digest
from review_probe import reason, diagnose
from review_queue import verify_passed
from scale_paths import propose

BASE = Path(".tools/sa-plan")


def load(path):
    return json.loads(path.read_bytes())


def candidates(rows):
    cohort = []
    for row in rows:
        if row["结构解析"] != "已拆分":
            continue
        gap = int(row["组件数"]) - int(row["可参照组件数"])
        if gap < 0 or row["引擎"] != "Forge":
            raise ValueError("Invalid pending row")
        if gap <= 1:
            cohort.append(dict(编号=str(len(cohort)+1), 中文名=row["中文名"], 英文名=row["英文名"],
                               脚本指纹=row["脚本指纹"], 候选印刷标识=row["候选印刷标识"],
                               分组=row["结果"], 匹配字段=row["后续处理"], 引擎="Forge"))
    if len(cohort) != len({row["英文名"] for row in cohort}):
        raise ValueError("Duplicate name")
    return cohort


def cohort_inputs(number):
    prev = BASE / f"batch{number-1}"
    wave = BASE / f"wave{number}"
    rows = candidates(read_rows(prev/f"第{number-1}批计数例外.csv"))
    if rows != read_rows(wave/"input.csv"):
        raise ValueError("Input changed after scan")
    scripts = load(wave/"raw.json")
    if set(scripts) != {r["英文名"] for r in rows}:
        raise ValueError("Script list mismatch")
    for r in rows:
        if hashlib.sha256(scripts[r["英文名"]].encode()).hexdigest() != r["脚本指纹"]:
            raise ValueError("Changed script")
    return rows, scripts


def active(number, jobs, seed=921):
    wave = BASE / f"wave{number}"
    ext = wave / "extended"
    rows, scripts = cohort_inputs(number)
    staged = load(BASE/f"batch{number}/planned-checks.json")["candidates"]
    if not staged.keys() <= scripts.keys():
        raise ValueError("Different staged cohort")
    source = {r["英文名"]:r for r in read_rows(ext/"probe/隔离对局排查.csv")}
    workers = [ext/"isolated.exe", BASE.parent/f"sa-check-current/worker{number}/mtgb-sa.exe"]
    hashes = [digest(p) for p in workers]
    results = wave/"active.jsonl"

    def probe(row):
        name = row["英文名"]
        index = int(row["编号"])-1
        use_full = name in staged
        deck = ext/("stress" if source[name]["隔离对局"]=="已出场" else "retry"
                    if source[name]["隔离对局"]=="未出场" else "probe")/f"deck{index}.tsv"
        key = source[name]["受检印刷"]
        if key not in row["候选印刷标识"].split("; ") or not any(
                line.split()[:3]==["1","main",key] for line in deck.read_text(encoding="utf8").splitlines()):
            raise ValueError("Wrong deck: "+name)
        cmd = [sys.executable,"-B","-X","utf8",review_interactions.__file__,"--play",str(deck),key,"--seed",str(seed)]

        def once():
            try:
                p = subprocess.run(cmd,env=dict(os.environ,MTGB_SA_WORKER=str(workers[use_full].resolve())),
                                   capture_output=True,encoding="utf8",errors="replace",timeout=65)
            except subprocess.TimeoutExpired:
                return "单牌对局超时",""
            return (reason(p.stderr) if p.returncode else ""),p.stdout

        error, raw = once()
        if not error:
            review_interactions.check_result(raw,key,seed)
        return dict(name=name,key=key,deck=str(deck),hash=digest(deck),worker=hashes[use_full],
                    staged=use_full,seed=seed,error=error,repeat=once()[0] if error else "",raw=raw)

    if jobs:
        with ThreadPoolExecutor(jobs) as pool, results.with_suffix(".tmp").open("w",encoding="utf8") as f:
            for record in pool.map(probe, sorted(rows,key=lambda r:r["英文名"] not in staged)):
                print(json.dumps(record,ensure_ascii=False),file=f,flush=True)
        results.with_suffix(".tmp").replace(results)
    if hashes != [digest(p) for p in workers]:
        raise ValueError("Worker changed")
    records = [json.loads(line) for line in results.read_bytes().splitlines()]
    if len(records)!=len(rows) or {r["name"] for r in records} != scripts.keys():
        raise ValueError("Incomplete active run")
    audit={}
    for rec in records:
        name = rec["name"]
        if (rec["staged"]!=(name in staged) or rec["worker"]!=hashes[name in staged] or
                rec["key"]!=source[name]["受检印刷"] or rec["seed"]!=seed or digest(Path(rec["deck"]))!=rec["hash"]):
            raise ValueError("Stale probe: "+name)
        counts = Counter()
        if rec["error"]:
            state = "中断复现" if rec["repeat"]==rec["error"] else "需复查"
        else:
            counts = review_interactions.check_result(rec["raw"],rec["key"],seed)
            state = "已出场" if counts["field_frames"] or any(k.startswith("stack_") for k in counts) else "未出场"
        audit[name] = dict(主动操作环境="完整候选" if name in staged else "隔离",
                           主动操作=state,主动操作诊断=rec["error"],战场点击=counts["battlefield"],
                           牌面堆叠=" ".join(sorted(k[6:] for k in counts if k.startswith("stack_"))))
    for is_staged in (True,False):
        print("staged" if is_staged else "isolated",Counter(r["主动操作"] for n,r in audit.items() if (n in staged)==is_staged))
    return audit


def focus(number, jobs):
    """Give unobserved X counterspells a stack, resurrection a graveyard, and C costs Wastes."""
    wave = BASE/f"wave{number}"
    ext = wave/"extended"
    worker = ext/"isolated.exe"
    dest = ext/"focus"
    dest.mkdir(exist_ok=True)
    before = digest(worker)
    scripts = load(wave/"raw.json")
    keys = {v:k for k,v in (line.split("\t") for line in (ext/"diagnostic.tsv").read_text(encoding="utf8").splitlines())}
    missed = [r for r in read_rows(ext/"retry/隔离对局排查.csv") if r["隔离对局"]=="未出场"]
    interrupted = [r for r in read_rows(ext/"stress/隔离对局排查.csv") if r["隔离对局"]=="中断"]
    rows = missed+interrupted

    def probe(row):
        name, key = row["英文名"], row["受检印刷"]
        path = dest/f'deck{int(row["编号"])-1}.tsv'
        if name in {r["英文名"] for r in interrupted}:
            path = ext/"stress"/path.name
            seed = 900
        else:
            seed = 998
            mine = {name:12}
            theirs = {"Island":28,"Divination":10,"Ornithopter":8,"Phyrexian Walker":14}
            script = scripts[name]
            if "SP$ Counter " in script:
                mine.update({"Island":18,"Mana Confluence":24,"Consider":6})
            elif "Origin$ Graveyard" in script:
                mine.update({"Mountain":16,"Swamp":20,"Arc Runner":12})
            elif "ManaCost:2 C C" in script:
                mine.update({"Wastes":36,"Ornithopter":12})
            else:
                mine.update({"Swamp":12,"Mountain":30,"Raging Goblin":6})
            data = "".join(f"{seat} main {keys[n]} {cnt}\n" for seat,deck in enumerate((mine,theirs),1)
                           for n,cnt in deck.items())
            if jobs:
                path.write_text(data,encoding="utf8")
            if path.read_text(encoding="utf8")!=data:
                raise ValueError("Changed deck")
        log=dest/(path.stem+".json")
        if jobs:
            if seed==900:
                cmd = [Path(review_interactions.__file__).with_name("replay_limited.py"),path,"--seeds",str(seed),"--watch",key,"--play-responses"]
            else:
                cmd = [review_interactions.__file__,"--play",path,key,"--seed",str(seed)]
            try:
                p=subprocess.run([sys.executable,"-B","-X","utf8",*cmd],env=dict(os.environ,MTGB_SA_WORKER=str(worker.resolve())),
                                 capture_output=True,encoding="utf8",errors="replace",timeout=90)
                error,raw = (reason(p.stderr) if p.returncode else ""),p.stdout
            except subprocess.TimeoutExpired:
                error,raw = "单牌对局超时",""
            log.write_text(json.dumps(dict(error=error,raw=raw,seed=seed,key=key,worker=before,deck=digest(path))),encoding="utf8")
        info = load(log)
        if (info["worker"],info["deck"],info["key"],info["seed"])!=(before,digest(path),key,seed):
            raise ValueError("Focus inputs changed")
        if info["error"]:
            result = "中断："+info["error"]
        elif seed==900:
            from review_probe import observed
            result = "已出场" if observed(info["raw"].splitlines(),key,str(seed)) else "未出场"
        else:
            counts=review_interactions.check_result(info["raw"],key,seed)
            result="已出场" if counts["field_frames"] or any(k.startswith("stack_") for k in counts) else "未出场"
        return name,result

    with ThreadPoolExecutor(max(1,jobs)) as pool:
        results=dict(pool.map(probe,rows))
    if digest(worker)!=before or len(results)!=len(rows):
        raise ValueError("Stale or duplicate focused probe")
    print(Counter(results.values()))
    return results


def scan(number, create=False):
    """Freeze the previous cohort once. Regenerate routes without changing admission."""
    from modular import localized
    wave=BASE/f"wave{number}"
    if create:
        from review_isolated import catalog
        prev=BASE/f"batch{number-1}"
        rows=candidates(read_rows(prev/f"第{number-1}批计数例外.csv"))
        raw=load(BASE/f"wave{number-1}/raw.json")
        scripts={r["英文名"]:raw[r["英文名"]] for r in rows}
        cache=BASE.parent/"sa-check-current/build-cache"
        expected=(cache.parent/f"worker{number-1}/printings.tsv").read_bytes().split(b"\n",1)[1]
        if expected!=(cache/"mtgb-printings.tsv").read_bytes():
            raise ValueError("Build cache and baseline differ")
        data=catalog(cache,rows,scripts,localized(),True)
        ext=wave/"extended"
        ext.mkdir(parents=True,exist_ok=False)
        write_rows(wave/"input.csv",rows)
        (wave/"raw.json").write_text(json.dumps(scripts,ensure_ascii=False),encoding="utf8")
        for k,contents in data.items():
            (ext/k).write_bytes(contents)
    rows,scripts=cohort_inputs(number)
    plans,blocked={},{}
    text=localized()
    for row in rows:
        name=row["英文名"]
        try:
            paths=propose(scripts[name])
            if not any("一"<=ch<="龥" for ch in text.get(name,"")):
                raise ValueError("缺中文说明")
            plans[name]=[row["脚本指纹"],paths]
        except ValueError as error:
            blocked[name]=str(error)
    frozen=wave/"proposals.json"
    if frozen.exists() and plans!=load(frozen):
        raise ValueError("Stored proposal changed")
    if not frozen.exists():
        frozen.write_text(json.dumps(plans,sort_keys=True,ensure_ascii=False,indent=2),encoding="utf8")
    print(len(rows),"scanned,",len(plans),"compiled,",len(blocked),"uncovered")
    return rows,scripts,plans,blocked


def replay(number, jobs):
    wave=BASE/f"wave{number}"
    ext=wave/"extended"
    rows,_=cohort_inputs(number)
    worker,table=ext/"isolated.exe",ext/"diagnostic.tsv"
    def check(label,path):
        folder=ext/label
        diagnose(folder,path, worker,table,max(jobs,1),
                 bool(jobs) and not (folder/"probes.jsonl").exists(),
                 retry=label=="retry",stress=label=="stress")
        result=read_rows(folder/"隔离对局排查.csv")
        return {r["英文名"]:r for r in result}
    first=check("probe",wave/"input.csv")
    extra={}
    for label,state in [("repeat","中断"),("retry","未出场"),("stress","已出场")]:
        subset=[r for r in first.values() if r["隔离对局"]==state]
        if not subset:
            continue
        path=ext/(label+".csv")
        if not path.exists() and jobs:
            write_rows(path,subset)
        if read_rows(path)!=subset:
            raise ValueError("Changed probe subset: "+label)
        extra.update(check(label,path))
    if set(first)!=set(extra) or len(first)!=len(rows):
        raise ValueError("Incomplete probe cohort")
    return first,extra


def responses(number, jobs):
    """Separate missing stack targets from ordinary no-show results."""
    wave = BASE / f"wave{number}"
    ext = wave / "extended"
    rows, scripts = cohort_inputs(number)
    probe = Path(__file__).with_name("probe_x_response.py")
    files = [probe, ext / "isolated.exe", ext / "diagnostic.tsv"]
    signatures = [digest(p) for p in files]
    dest = ext / "responses"
    if jobs:
        dest.mkdir(exist_ok=True)
    selected = [row for row in rows if "SP$ Counter " in scripts[row["英文名"]]
                and "ManaCost:X " in scripts[row["英文名"]]]

    def run(row):
        name = row["英文名"]
        path = dest / (row["编号"] + ".json")
        if jobs:
            p = subprocess.run([sys.executable, "-B", "-X", "utf8", probe, wave, name],
                               capture_output=True, encoding="utf8", errors="replace", timeout=60)
            record = dict(name=name, signatures=signatures, script=row["脚本指纹"],
                          rc=p.returncode, out=p.stdout, err=p.stderr)
            path.write_text(json.dumps(record, ensure_ascii=False), encoding="utf8")
        data = load(path)
        if (data["name"], data["signatures"], data["script"]) != (name, signatures, row["脚本指纹"]):
            raise ValueError("Stale X probe: " + name)
        if data["rc"]:
            if "没有能支付的 X 值" not in data["err"]:
                raise RuntimeError(data["err"])
            return name, "备足法术力后仍未列出合法的 X=2"
        if json.loads(data["out"]) == ["cancel"]:
            return name, "选择 X=2 后仅可取消，未列出堆叠上的咒语"
        return name, "出现目标选项，需另验证结算"

    with ThreadPoolExecutor(max(1, jobs)) as pool:
        result = dict(pool.map(run, selected))
    if signatures != [digest(p) for p in files]:
        raise ValueError("X probe inputs changed")
    print(Counter(result.values()))
    return result


def report(number):
    wave=BASE/f"wave{number}"
    out=BASE/f"batch{number}"
    rows,scripts,plans,blocked=scan(number)
    first,second=replay(number,0)
    checks=active(number,0)
    focused=focus(number,0)
    counters=responses(number,0)
    trial=load(out/"trial.json")
    old=load(BASE/f"batch{number-1}/trial.json")
    delta=trial["cards"].keys()-old["cards"].keys()
    if not old["cards"].items()<=trial["cards"].items() or not delta<=plans.keys():
        raise ValueError("Changed trial scope")
    passed,pending=[],[]
    prefix=f"第{number}批"
    for row in rows:
        n=row["英文名"]
        orig,extra=first[n],second[n]
        variable=next(s[13:] for s in scripts[n].splitlines() if s.startswith("SVar:X:Count$"))
        row.update(计数表达式=variable,受检印刷=orig["受检印刷"],首轮=orig["隔离对局"],
                   首轮诊断=orig["诊断"],复测=extra["隔离对局"],复测诊断=extra["诊断"],
                   定向复测=focused.get(n,""),反击响应=counters.get(n,""),**checks[n])
        if n in delta:
            if (plans[n]!=[trial["cards"][n],trial["checks"][n]["paths"]] or
                    row["主动操作"] in ("中断复现","需复查")):
                raise ValueError("Unverified staged result: "+n)
            passed.append(row)
            continue
        problems=[r["诊断"] for r in (orig,extra) if r["隔离对局"]=="中断"]
        if checks[n]["主动操作诊断"]:
            problems.append(checks[n]["主动操作诊断"])
        if focused.get(n,"").startswith("中断："):
            problems.append(focused[n][3:])
        if n in counters:
            kind="反击响应专项"
        elif problems:
            kind="隔离中断"
        elif "已出场" not in (row["主动操作"],row["首轮"],row["复测"],row["定向复测"]):
            kind="需定向出场"
        else:
            kind="缺专项证据"
        pending.append(row)
        row.update(专项验证="未完成",待验证项=blocked.get(n,"候选未通过或未纳入本批"),后续处理=kind,
                   受检帧数="",效果用例="",新增印刷数=0,核验路径="")
    proofs=verify_passed(BASE,number,passed,trial)
    if len(passed)!=len(delta) or not rows or len(passed)+len(pending)!=len(rows):
        raise ValueError("Cohort was not partitioned")
    write_rows(out/(prefix+"逐牌核验.csv"),passed)
    write_rows(out/(prefix+"全量分流.csv"),rows)
    if pending:
        write_rows(out/(prefix+"分组剩余.csv"),pending)
    for label in ("缺专项证据","隔离中断","需定向出场","反击响应专项"):
        subset=[r for r in pending if r["后续处理"]==label]
        if subset:
            write_rows(out/(prefix+label+".csv"),sorted(subset,key=lambda r:(r["待验证项"],r["计数表达式"])))
    print(len(passed),"admitted,",len(proofs),"printings,",Counter(r["后续处理"] for r in pending))


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("number",type=int)
    cli.add_argument("step",choices=["freeze","scan","replay","active","focus","responses","report"])
    cli.add_argument("--jobs",type=int,choices=range(7),default=0)
    args=cli.parse_args()
    if args.step in ("scan","freeze"):
        scan(args.number,args.step=="freeze")
    elif args.step=="report":
        report(args.number)
    else:
        {"replay":replay,"active":active,"focus":focus,"responses":responses}[args.step](args.number,args.jobs)
