"""Match immutable cohort identities with native and protocol diagnostics.

No test run in this file changes catalog approval. Only a verified delta from
pipeline.py can move a row out of the pending file.
"""
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re


def load(path):
    return json.loads(path.read_bytes())


def attempts(path, expected):
    rows = {}
    with path.open(encoding="utf8") as stream:
        for line in stream:
            index, info = json.loads(line)
            if index not in expected or index in rows or info["stage"] not in (
                    "create", "fixture", "payment", "setup", "pay", "play", "resolved"):
                raise ValueError(f"Unexpected probe {index} in {path}")
            rows[index] = info
    if rows.keys() != expected:
        raise ValueError(f"Incomplete diagnostics: {len(expected - rows.keys())}")
    return rows


def classify(info):
    err = info.get("stderr", "")
    if info["stage"] == "resolved":
        return "待核对效果和交互分支"
    if "unregistered token" in err or "找不到衍生物来源" in err:
        return "衍生物定义与来源"
    if "multi-target" in err:
        return "多目标顺序、取消与合法性"
    if "搜寻区域" in err or "不可展示该牌库" in err or "不可见 Hand" in err:
        return "搜寻与私有区域可见性"
    if "PickTargets" in err:
        return "可选目标或多个触发目标"
    if "PickOptions" in err:
        return "可选结算或支付分支"
    if info["stage"] == "pay":
        return "费用与支付选项"
    if info["stage"] == "setup":
        return "起手与对局准备"
    return "补充合法施放时机、资源或目标"


def native_slots(row, script, actions, zones):
    name, sha = row["英文名"], row["脚本指纹"]
    if hashlib.sha256(script.encode()).hexdigest() != sha:
        raise ValueError("Changed script: " + name)
    slots = []
    for report, prefix, marker in ((actions, "", "A:AB$"), (zones, "zone", "T:Mode$ ChangesZone")):
        if report["scripts"][name] != sha or report["runtime"][name] != actions["runtime"][name]:
            raise ValueError("Mismatched engine probe: " + name)
        cases = report["actions"][name]
        required = {prefix+str(i) for i in range(sum(l.startswith(marker) for l in script.splitlines()))}
        if not prefix:
            required.add("cast")
        if cases.keys() != required:
            raise ValueError("Missing or unexpected action: " + name)
        slots.extend(cases.values())
    return len(slots), all(x == "resolved" for x in slots), sha != actions["runtime"][name]


def review(previous, probes, run, verified=None):
    with previous.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    source, _ = load(probes/"input.json")
    actions, zones = [load(probes/f"{part}.json") for part in ("actions","zones")]
    if actions["engine"] != zones["engine"] or actions["probe_sha256"] != zones["probe_sha256"]:
        raise ValueError("Engine or probe changed")
    index = {int(r["编号"])-1:r for r in rows}
    names = {r["英文名"] for r in rows}
    if len(index) != len(rows) or len(names) != len(rows):
        raise ValueError("Duplicate cohort identity")
    first = attempts(run/"duel.jsonl", index.keys())
    retry = attempts(run/"retry.jsonl", {i for i,v in first.items() if v["stage"]!="resolved"})
    # This optional recheck runs after token templates have been registered.
    # Count the visible token body separately from the parent spell.
    token_recheck, bodies = {}, set()
    token_dir = run/"token"
    if (token_dir/"out.json").exists():
        profiles = load(token_dir/"sandbox-cases.json")
        ids = {i for i in index if source[i][0] in profiles}
        if len(ids)!=len(profiles):
            raise ValueError("Unknown token rerun identity")
        token_recheck = attempts(token_dir/"tokens.jsonl",ids)
        result = load(token_dir/"out.json")
        expectations = load(Path(__file__).with_name("token_preflight.json"))
        bodies = set(result["passed"])
        if (bodies != expectations.keys() or result["errors"] or not bodies <= profiles.keys()
                or len(bodies) != len(result["passed"])):
            raise ValueError("Missing token body results")
        if result["worker"] != hashlib.sha256((token_dir/"mtgb-sa.exe").read_bytes()).hexdigest():
            raise ValueError("Wrong token worker")
        from token_preflight import verify_board
        for i,info in token_recheck.items():
            n = source[i][0]
            if n in bodies:
                sha,expected = expectations[n]
                if sha != index[i]["脚本指纹"] or info["stage"] != "resolved":
                    raise ValueError("Token recheck changed: " + n)
                verify_board(expected,info["board"])
    # A spell needing a target in a graveyard, on the stack or in combat
    # cannot be categorized solely from a generic first-main-phase test.
    special = {}
    if (run/"specific.jsonl").exists():
        eligible = {i for i in retry if classify(token_recheck.get(i,retry[i])) in (
            "补充合法施放时机、资源或目标", "费用与支付选项")}
        for suffix,ids in (("",eligible-token_recheck.keys()),("-token",eligible & token_recheck.keys())):
            special.update(attempts(run/("specific"+suffix+".jsonl"), ids))
        for v in special.values():
            if v["stage"]=="resolved" and ("spell" not in v["stacks"] or v["leaks"]):
                raise ValueError("Invalid specialized cast")
    delta = {}
    if verified:
        delta = load(verified/"new-printings.json")
        receipt = load(verified/"promoted.json")
        trial = load(verified/"trial.json")
        if (not set(delta.values()) <= names or trial["engine"] != actions["engine"]
                or receipt["names"] != len(set(delta.values())) or receipt["printings"] != len(delta)):
            raise ValueError("Delta is outside cohort")
        for platform in ("win", "linux"):
            if load(verified/f"per-print-{platform}.json")["passed"] != delta:
                raise ValueError("Missing printing proof: " + platform)
    passed = set(delta.values())
    for i,row in index.items():
        name,script,_ = source[i]
        if name != row["英文名"]:
            raise ValueError("Reordered source at " + str(i))
        count,ok,adapted = native_slots(row,script,actions,zones)
        info = retry.get(i,first[i])
        note = classify(special.get(i,token_recheck.get(i,info)))
        if name in bodies:
            note = "已验证衍生物数量、归属、身材及横置，待验母牌其余效果与交互"
        row.update(定向场景复测=special[i]["stage"] if i in special else "",
                   衍生物复测=token_recheck[i]["stage"] if i in token_recheck else "")
        if name in passed:
            keys = {k for k,n in delta.items() if n==name}
            if keys != set(row["候选印刷标识"].split("; ")) or trial["cards"][name] != row["脚本指纹"]:
                raise ValueError("Incomplete printing coverage for " + name)
            row.update(引擎="SA",专项验证="通过",待验证项="",效果用例=" / ".join(trial["checks"][name]["paths"]))
            note = "正式双端验证通过"
        row.update(基础路径数=count,基础路径检查="通过" if ok else "复查",
                   基础测试使用修正版="是" if adapted else "否",
                   隔离试跑=first[i]["stage"],单独复试=retry[i]["stage"] if i in retry else "",
                   后续处理=note)
    pending = [r for r in rows if r["英文名"] not in passed]
    return rows,pending


def write_csv(path, rows, fields):
    with path.open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.DictWriter(stream,fields)
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("previous", "probes", "run", "verified"):
        parser.add_argument("--"+field, type=Path, required=True)
    args = parser.parse_args()
    rows,pending = review(**vars(args))
    batch = re.fullmatch(r"batch(\d+)",args.verified.name)[1]
    blockers = [r for r in pending if (r["定向场景复测"] or r["衍生物复测"] or
                r["单独复试"] or r["隔离试跑"]) != "resolved"]
    for suffix,items in (("逐牌核验",rows),("待专项验证",pending),
                         ("交互复查",sorted(blockers, key=lambda r:r["后续处理"]))):
        write_csv(args.verified/f"第{batch}批{suffix}.csv",items,list(rows[0]))
    print(len(rows),len(pending),Counter(r["后续处理"] for r in pending))
