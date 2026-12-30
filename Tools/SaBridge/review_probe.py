"""Isolated two-seat diagnostics. Never write the approval ledger from a probe."""
import argparse
import csv
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

from review_matrix import digest, followups


def reason(error):
    if error == "timeout":
        return "单牌对局超时"
    if "overflowed its stack" in error:
        return "调用栈溢出"
    if "multi-target cast requires a separate decision" in error:
        return "施放时需要独立的多目标选择"
    if "unregistered token" in error:
        return "隔离目录未注册衍生物模板"
    if "registered SA card" in error:
        return "隔离目录牌名查找失败"
    purpose = re.search(r'purpose: (\w+)', error)
    if purpose:
        return {"LoopRepeat":"循环次数选择", "PayCost":"可选费用支付", "TriggerTargets":"触发异能目标选择",
                "Optional":"是否执行可选效果", "Search":"搜寻与选择范围", "Discard":"弃牌选择"}.get(
                    purpose[1], "决策类型 " + purpose[1])
    detail = next((s for s in error.splitlines() if re.match(r'^[一-龥]', s)), None)
    if detail:
        return detail.split("{")[0][:80]
    return "对局未完成，需查看日志"


def observed(lines, key, seed="819"):
    if [line.split()[:2] for line in lines] != [[seed,"normal"],[seed,"reversed"]]:
        raise ValueError("Incomplete seat pair")
    total = 0
    for line in lines:
        prefix, raw = line.rsplit(' {"stack"',1)
        if len(bytes.fromhex(prefix.split()[-1])) != 32:
            raise ValueError("Invalid trace")
        public = json.loads('{"stack"'+raw)
        cards = set(public["stack"]+public["battlefield"])
        if cards - {key}:
            raise ValueError("Wrong printing in public trace")
        total += int(key in cards)
    return total


def slow_table(name, key, mapping):
    """Give expensive cards time, with legal friendly and opposing targets."""
    keys = {value: printing for printing, value in mapping.items()}
    decks = [{key: 12, keys["Mana Confluence"]: 28, keys["Ornithopter"]: 3},
             {keys["Plains"]: 32, keys["Glorious Anthem"]: 4, keys["Phyrexian Walker"]: 4}]
    if name in {"Dead Drop", "Temporal Trespass", "Profound Journey"}:
        # The normal Mana Confluence draw can end the game before ten mana.
        # A slow opponent and self-mill also make graveyard spells playable.
        land = "Island" if name == "Temporal Trespass" else "Swamp" if name == "Dead Drop" else "Plains"
        spells = {key: 10, keys[land]: 26}
        if name == "Profound Journey":
            spells.update({keys["Mountain"]: 12, keys["Arc Runner"]: 6})
        else:
            spells[keys["Island"]] = spells.get(keys["Island"], 0) + 10
            spells[keys["Consider"]] = 8
        decks = [spells, {keys["Plains"]: 32, keys["Phyrexian Walker"]: 8}]
    if name == "Reiterate":
        decks[1][keys["Holy Day"]] = 10
    return "".join(f"{side} main {printing} {count}\n" for side, deck in enumerate(decks, 1)
                   for printing, count in deck.items())


def stress_table(row, key, mapping):
    """Second fixture for pending cards. Keep the ordinary two-seat probes immutable."""
    field = row["匹配字段"]
    mine = {key: 12}
    keys = {name: printing for printing, name in mapping.items()}
    if mapping[key] != row["英文名"]:
        raise ValueError("Wrong candidate for interaction replay")
    if field in ("keyword Storm", "keyword Conspire"):
        # Cheap spells and creatures of different colours give more opportunities
        # for copies than the fast table of colourless creatures.
        support = {"Mana Confluence": 23, "Mox Ruby": 3, "Mox Sapphire": 3, "Memnite": 4,
                   "Expedition Envoy": 3, "Flying Men": 3, "Raging Goblin": 3, "Llanowar Elves": 3,
                   "Lantern Kami": 3}
    elif any(word in field for word in ("Delve", "Threshold", "Delirium", "ChangeZone", "ChangesZone", "TriggeredTarget")):
        support = {"Mana Confluence": 22, "Island": 7, "Consider": 9, "Arc Runner": 5, "Bone Saw": 5}
    else:
        support = {"Mana Confluence": 24, "Memnite": 6, "Lantern Kami": 6, "Giant Growth": 4,
                   "Consider": 4, "Llanowar Elves": 4}
    opponent = {"Mana Confluence": 24, "Runeclaw Bear": 8, "Glorious Anthem": 5,
                "Ornithopter": 8, "Shock": 5, "Murder": 5, "Holy Day": 5}
    if row["英文名"] in support or row["英文名"] in opponent:
        raise ValueError("Candidate is also a helper")
    mine.update({keys[name]: amount for name, amount in support.items()})
    decks = [mine, {keys[name]: amount for name, amount in opponent.items()}]
    if any(sum(deck.values()) != 60 for deck in decks):
        raise ValueError("Incomplete fixture")
    return "".join(f"{side} main {printing} {count}\n" for side, deck in enumerate(decks, 1)
                   for printing, count in deck.items())


def diagnose(root, queue, worker, printings, jobs, rerun, supplemental=None, retry=False, stress=False):
    if retry and supplemental:
        raise ValueError("A supplemental run cannot consume another retry")
    if stress and (retry or supplemental):
        raise ValueError("Interaction probes must be reported independently")
    seed_arg = "900" if stress else "712" if retry else "819"
    with queue.open(encoding='utf-8-sig',newline='') as f:
        rows = list(csv.DictReader(f))
    pending = {r["英文名"]:r for r in rows}
    indexes = {int(r["编号"])-1 for r in rows}
    if len(pending)!=len(rows) or len(indexes)!=len(rows) or any(r['引擎']!="Forge" for r in rows):
        raise ValueError("Expected unique pending rows")
    worker = worker.resolve()
    stamp = digest(worker)
    data = printings.read_text(encoding="utf8").splitlines()
    mapping = dict(line.split("\t") for line in data)
    if len(mapping)!=len(data):
        raise ValueError("Duplicate sandbox printing")
    root.mkdir(exist_ok=True, parents=True)
    raw = root/'probes.jsonl'
    pairs = {}
    for setup,key in followups(pending, mapping):
        name = mapping[key]
        idx = int(pending[name]['编号'])-1
        if key not in pending[name]['候选印刷标识'].split('; '):
            raise ValueError("Sandbox printing mismatch: "+name)
        if retry:
            setup = slow_table(name, key, mapping)
        if stress:
            setup = stress_table(pending[name], key, mapping)
        pairs[name] = (root/f'deck{idx}.tsv',setup,key,idx)

    def play(name):
        path,setup,key,idx = pairs[name]
        path.write_text(setup, encoding='utf8')
        command = [sys.executable,'-B','-X','utf8',str(Path(__file__).with_name("replay_limited.py")),
                   str(path),'--seeds',seed_arg,'--watch',key,'--play-responses']
        try:
            proc = subprocess.run(command,env=dict(os.environ,MTGB_SA_WORKER=str(worker)),
                                  capture_output=True,encoding='utf8',errors='replace',timeout=35)
            code,trace,err = proc.returncode,proc.stdout.splitlines(),proc.stderr[-1600:]
        except subprocess.TimeoutExpired:
            code,trace,err = -1,[],"timeout"
        return dict(name=name,index=idx,worker=stamp,status=code,trace=trace,err=err,slow_table=retry)

    if rerun:
        tmp = raw.with_suffix(".tmp")
        with ThreadPoolExecutor(jobs) as pool, tmp.open("w",encoding="utf8") as out:
            for v in pool.map(play,pairs):
                print(json.dumps(v,ensure_ascii=False),file=out,flush=True)
        tmp.replace(raw)
    traces = [json.loads(line) for line in raw.read_text(encoding='utf8').splitlines()]
    if len(traces)!=len(rows) or {v["name"] for v in traces}!=set(pending) or digest(worker)!=stamp:
        raise ValueError("Incomplete or stale diagnostic")
    retries = {}
    if supplemental:
        extra = [json.loads(line) for line in (supplemental/'probes.jsonl').read_text(encoding='utf8').splitlines()]
        retries = {v['name']:v for v in extra}
        if len(retries)!=len(extra):
            raise ValueError("Duplicate supplemental diagnostic")
    counts = Counter()
    for v in traces:
        path,setup,key,idx = pairs[v["name"]]
        if idx!=v["index"] or stamp!=v["worker"] or path.read_text(encoding="utf8")!=setup:
            raise ValueError("Stale diagnostic: "+v["name"])
        seed = seed_arg
        if v["name"] in retries:
            if v["status"] or observed(v["trace"],key):
                raise ValueError("Cannot replace a failure or a completed observation")
            v = retries.pop(v["name"])
            seed = "712"
            deck = (supplemental/path.name).read_text(encoding="utf8").splitlines()
            expected = slow_table(v["name"], key, mapping) if v.get("slow_table") else setup
            if deck != expected.splitlines():
                raise ValueError("Stale retry deck")
            if v["worker"]!=stamp or idx!=v["index"] or not any(line.split()[:3]==["1","main",key] for line in deck):
                raise ValueError("Mismatched supplemental diagnostic")
        if v["status"]:
            state,detail = "中断",reason(v["err"])
        else:
            count = observed(v["trace"],key,seed)
            state = "已出场" if count else "未出场"
            detail = f"两局中有 {count} 局在堆叠或战场看到此牌"
        counts[state] += 1
        pending[v["name"]].update(隔离对局=state,诊断=detail,受检印刷=key,对局种子=seed)
    if retries:
        raise ValueError("Unmatched supplemental diagnostic")
    with (root/"隔离对局排查.csv").open("w",encoding="utf-8-sig",newline="") as f:
        writer = csv.DictWriter(f,fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    return dict(counts)


if __name__=="__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ("root","queue","worker","printings"):
        cli.add_argument(arg,type=Path)
    cli.add_argument("--run",action="store_true",help="Run both seats instead of auditing recorded probes")
    cli.add_argument("--jobs",type=int,choices=range(1,7),default=4)
    cli.add_argument("--supplemental",type=Path,help="Additional seat pairs for cards absent from both initial games")
    cli.add_argument("--retry", action="store_true", help="Use the slower supplemental fixture on missing cards only")
    cli.add_argument("--stress", action="store_true", help="Separate interaction fixtures for unresolved cards")
    args = cli.parse_args()
    print(diagnose(args.root,args.queue,args.worker,args.printings,args.jobs,args.run,args.supplemental,args.retry,args.stress))
