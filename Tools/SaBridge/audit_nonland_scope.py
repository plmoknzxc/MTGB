"""Reconcile a fixed nonland backlog against actual installation and replay receipts."""
import argparse
import csv
import hashlib
import json
from collections import defaultdict
from pathlib import Path
from pipeline import check_worker

ROOT = Path(__file__).resolve().parents[2]
BATCHES = ROOT/".tools/sa-plan"

# These checks require a live draft table. Combat-only probes cannot certify them.
DRAFT_CHECKS = {
    "Agent of Acquisitions":"逐张取完整包，本轮余下各手跳过，下轮恢复，不阻塞其他席位",
    "Cogwork Librarian":"多取一张并将图书管理员放回该包，原子提交，重复请求不可重复取牌",
    "Cogwork Spy":"展示抓到的探子，只向授权席展示此包下一张被抓的牌，空包无泄露",
    "Illusionary Informant":"选定牌手并翻面，私看其下一抓，重连后不可重复触发",
    "Leovold's Operative":"多取一张后翻面，下包跳过取牌并传出，之后恢复抓牌",
    "Lore Seeker":"展示后可加一包，下一手从新包抓取，验证传递和本轮结束条件",
    "Whispergear Sneak":"翻面后私看未开包或无人查看的包，不影响牌序和其他席位可见性",
}

# A probe reaching turn eight does not prove any of these interactions.
OPEN_INTERACTIONS = {
    **dict.fromkeys(("Barkweave Crusher", "Benalish Faithbonder", "Coalition Skyknight",
                     "Coalition Warbrute", "Hexbane Tortoise"),
                    "征召横置后，SA 直接提高力量，缺少可响应的触发和结算时取值"),
    **dict.fromkeys(("Jaheira, Harper Emissary", "Karlach, Raging Tiefling", "Wilson, Bear Comrade"),
                    "主脚本未包含专精后的五个牌面，合并后仍需检验后续异能和双方显示"),
    "Axebane Ferox":"守护要求搜证4，需校验坟墓场选牌、总法术力值及拒付",
    "Bloodbraid Challenger":"逸脱放逐另外三张牌后仍触发倾曳，检验取消与置底顺序",
    "Chorus of the Conclave":"15个产费源施放一费生物时，SA 只列出追加0至10点，未覆盖追加11至14点",
    "Desperate Ritual":"通联古咒时展示并保留手牌，校验费用和附加产费顺序",
    "Fanatic of Rhonas":"力量4门槛、两种产费及永生复制品的颜色、身材和产费",
    "Gleemox":"牌组上限为零，需核对禁用范围及特殊模式下的产费",
    "Gorm the Great":"牌库有搭档时进场未观察到搭档检索，另须验证强制多重阻挡与其他限制的冲突",
    "Imperial Hullbreachers":"多次支付小队费用、复制品数量与多个战嚎触发",
    "Jegantha, the Wellspring":"行侣组牌限制、移入手牌及五色法术力的支付限制",
    "Lunar Hatchling":"基本地循环，逸脱同时放逐场上一张地及坟墓场另外五张牌",
    "Lys Alana Dignitary":"展示或操控妖精与支付替代费用，坟墓场妖精条件产费",
    "Old Fogey":"时间跳跃、累积维持、回响、消退与多项战斗异能共同作用",
    "Panglacial Wurm":"搜寻中施放后恢复搜寻和洗牌，保证牌库信息可见范围",
    "Ruthless Radrat":"每次小队费用放逐四张不同牌，复制品和威慑阻挡验证",
    "Serum Powder":"调度期间可选放逐全手再抓等量，保留已调度次数",
    "Spectral Snatcher":"沼泽循环、守护弃牌及支付方手牌隐私",
    "Surging Sentinels":"涟波4、连续施放同名牌、未施放牌置底顺序和先攻",
    "Titania, Rugged Rumbler":"施放附加费用与守护的两次独立弃牌或支付选择",
    "Zephyrim":"奇迹首次抓牌展示、替代施放与小队追加费用",
}

# Describe the outstanding evidence without using the probe to grant access.
PENDING = {
    "Mayhem":"弃牌后施放时机、替代费用和下一回合失效",
    "Eternalize":"坟墓场启动、放逐费用、复制品颜色与身材",
    "Web-slinging":"回手费用、可选对象和取消",
    "Amplify":"展示同类牌的数量、公开范围和进场指示物",
    "Enlist":"横置协助者的资格、力量变化与响应",
    "Provoke":"重置阻挡者、强制阻挡冲突与目标失效",
    "Freerunning":"战斗伤害来源与替代费用时限",
    "Reinforce":"手牌弃置、目标、指示物及响应",
    "Warp":"替代费用、结束步骤放逐及再次施放",
    "Champion":"进场放逐、离场归还与响应顺序",
    "Assist":"另一位牌手支付通用费用的选择、拒绝与撤回",
    "Mobilize":"衍生物数量、横置进攻对象和结束步骤牺牲",
    "Plot":"面朝上放逐、跨回合免费施放及时间限制",
    "Transmute":"弃牌、同法术力值检索、展示与洗牌",
    "Transfigure":"牺牲自身与同法术力值生物检索",
    "Double team":"生成复制牌、手牌可见性与异能移除",
    "Surge":"先前施放记录、替代费用和回合重置",
    "Dredge":"抓牌替代、牌库不足及磨牌后回手",
    "Increment":"实付法术力与力量或防御力的比较及指示物变化",
    "Squad":"追加费用次数和复制衍生物数量",
    "Specialize":"弃牌选色、转换牌面及区域限制",
    "Graft":"进场指示物、可选转移和零防御力处理",
    "Spectacle":"对手失去生命后的替代费用和回合重置",
    "Ripple":"翻牌数量、同名牌施放及剩余牌置底",
    "Miracle":"首次抓牌展示与替代费用窗口",
}


def pending_reason(name, keys, original):
    if name in DRAFT_CHECKS:
        return "轮抓联验 · "+DRAFT_CHECKS[name]
    if name in OPEN_INTERACTIONS:
        return OPEN_INTERACTIONS[name]
    if "TypeCycling:" in keys:
        extra=[]
        if "Escape:" in keys:
            extra.append("逸脱时放逐场上的地及坟墓场其他牌")
        if "Eternalize:" in keys:
            extra.append(PENDING["Eternalize"])
        if "Ward:Discard" in keys:
            extra.append("守护弃牌的支付、拒绝与手牌可见性")
        if "TypeCycling:Artifact:" in keys:
            extra.append("神器共鸣减费及排除非地神器")
        return "、".join([original,*extra])
    if not original.startswith("未完成所列关键词"):
        return original
    details=[]
    for key in keys.split("、"):
        if key.startswith("If CARDNAME is unblocked"):
            details.append("未受阻挡时的伤害分配")
        elif key.startswith("You assign combat damage"):
            details.append("防御方分配攻击生物战斗伤害的权限")
        elif key.startswith("You draw cards from the bottom"):
            details.append("牌库底抓牌与其他抓牌替代效果的顺序")
        elif key.startswith("While you're searching"):
            details.append("检索牌库时施放的时机与检索继续")
        elif key.partition(":")[0] in PENDING:
            details.append(PENDING[key.partition(":")[0]])
    if name=="Force of Savagery":
        return "零防御力生物的状态动作、存活条件及践踏"
    return "、".join(details) or original


def require(cond, detail):
    if not cond:
        raise ValueError(detail)


def read(path):
    return json.loads(path.read_bytes())


def digest(data):
    return hashlib.sha256(data).hexdigest()


def receipt(batch, current):
    d=BATCHES/f"batch{batch}"
    promoted=read(d/"promoted.json")
    delta=read(d/"new-printings.json")
    plan=read(d/"plan.json")
    require(len(delta)==promoted["printings"] and len(set(delta.values()))==promoted["names"], batch)
    require(plan["tests_run"] and not plan["lost_cases"] and not plan["missing_mechanic_cases"],batch)
    for platform,exe,install in [
            ("win","mtgb-sa.exe","Assets/StreamingAssets/SaRuntime"),
            ("linux","mtgb-sa",".tools/sa-server-linux")]:
        checks=read(d/f"{platform}-protocol.json")
        replay=read(d/f"per-print-{platform}.json")
        require(checks["passed"] and checks["unchanged"] and checks["exit_codes"],platform)
        require(all(code==0 for code in checks["exit_codes"].values()),platform)
        require(replay==dict(passed=delta,worker=checks["sha256"][exe]),platform)
        if batch==current:
            check_worker(ROOT/install,exe,checks,plan["printing_sha256"])
            actual=dict(line.split("\t") for line in (ROOT/install/"printings.tsv").read_text(encoding="utf8").splitlines()[1:])
            require(all(actual.get(k)==n for k,n in delta.items()),platform)
    return delta


def audit(base, current, scope, replays=None):
    with (BATCHES/f"batch{base}/deferred.csv").open(encoding="utf-8-sig",newline="") as f:
        todo=list(csv.reader(f))[1:]
    names={r[1] for r in todo}
    scripts=read(scope/"scripts.json")
    trials=[json.loads(l) for l in (scope/"probe.jsonl").read_bytes().splitlines()]
    probe={p["name"]:p["result"] for p in trials}
    require(len(names)==len(todo)==len(trials) and names==set(scripts)==set(probe),"scope mismatch")
    d=BATCHES/f"batch{current}"
    catalog={r["name"]:r for r in map(json.loads,(d/"cards.jsonl").read_bytes().splitlines())}
    approved=read(d/"trial.json")
    require(approved==read(Path(__file__).with_name("approved_keywords.json")),"installed profiles differ")
    outside={(r['name'],k,v) for r in map(json.loads,(BATCHES/f'batch{base}'/'cards.jsonl').read_bytes().splitlines())
             if r['name'] in names for k,v in r['prints'].items() if v in ('outside_search','other_layout')}
    records={}
    for batch in range(base+1,current+1):
        for k,n in receipt(batch,current).items():
            if n in names:
                require(k not in records,"duplicate "+k)
                records[k]=(n,batch)
    rows=[]
    branches=advanced=active=0
    for zh,n,reason,gap,keys,code in todo:
        card=catalog[n]
        sha=digest(scripts[n].encode())
        require(card["script_sha256"]==sha and set(card["prints"])==set(code.split("、")),n)
        b=probe[n].get("branches",[])+probe[n].get("funded",[])
        branches+=len(b)
        reached=sum(v["stage"]=="two_cycles" and v.get("turn",0)>=8 for v in b)
        advanced+=reached
        state=card["status"]=="active"
        require(state==(n in approved["cards"]),n)
        batch=""
        excluded={k:v for k,v in card["prints"].items() if v in ("outside_search","other_layout")}
        require(excluded=={k:v for name,k,v in outside if name==n},n)
        if state:
            included=set(card["prints"])-excluded.keys()
            require(approved["cards"][n]==sha and included and all(card["prints"][k]=="active" for k in included),n)
            code="、".join(k for k in code.split("、") if k in included)
            checks=approved["checks"][n]["requires"]
            require(checks and set(checks)<=set(card["cases"]),n)
            batches={records[k] for k in included}
            require(len(batches)==1 and next(iter(batches))[0]==n,n)
            batch=next(iter(batches))[1]
            active+=1
            reason="、".join(card["cases"])
            gap=""
        else:
            reason=pending_reason(n,keys,reason)
            require(not set(card["prints"]).intersection(records) and "active" not in card["prints"].values(),n)
        rows.append(["SA" if state else "Forge",zh,n,batch,code,keys,len(b),reached,reason,gap])
    expected={k:n for k,(n,_) in records.items()}
    keys=[key for n in names for key in catalog[n]["prints"]]
    require(len(keys)==len(set(keys)), "overlapping printing IDs")
    for platform,exe,folder in [("win","mtgb-sa.exe","Assets/StreamingAssets/SaRuntime"),
                                ("linux","mtgb-sa",".tools/sa-server-linux")]:
        runtime=ROOT/folder
        installed=dict(line.split("\t") for line in (runtime/"printings.tsv").read_text(encoding="utf8").splitlines()[1:])
        require({k:installed[k] for k in keys if k in installed}==expected,platform+" scope mismatch")
        if replays is not None:
            require(read(replays/f"{platform}.json")==dict(worker=digest((runtime/exe).read_bytes()),passed=expected),
                    platform+" stale or incomplete scope replay")
    draft=[row for row in rows if row[0]=="Forge" and row[2] in DRAFT_CHECKS]
    with (scope/"draft-pending.csv").open("w",encoding="utf-8-sig",newline="") as f:
        w=csv.writer(f)
        w.writerow(["中文名","英文名","印刷编号","轮抓实装后联验"])
        w.writerows([row[1],row[2],row[4],DRAFT_CHECKS[row[2]]] for row in draft)
    with (scope/"outside-search.csv").open("w",encoding="utf-8-sig",newline="") as f:
        csv.writer(f).writerows([["英文名","原本未列入接入范围的印刷编号","原因"],*sorted(outside)])
    groups=defaultdict(list)
    for row in rows:
        if row[0]=="Forge" and row[2] not in DRAFT_CHECKS:
            groups[row[8]].append(row)
    with (scope/"pending-groups.csv").open("w",encoding="utf-8-sig",newline="") as f:
        w=csv.writer(f)
        w.writerow(["待验证项（轮抓联验另列）","牌名数","印刷数","中文名","英文名"])
        for reason,group in sorted(groups.items(),key=lambda item:-len(item[1])):
            w.writerow([reason,len(group),sum(len(r[4].split("、")) for r in group),
                        "、".join(r[1] for r in group),"、".join(r[2] for r in group)])
    # Keep the requested 213 distinct from previously validated names and draft-only cards.
    if base == 91 and current >= 98:
        frozen=read(Path(__file__).with_name("nonland_213.json"))
        require(len(frozen)==213 and not set(frozen).intersection(DRAFT_CHECKS),"nonland 213 scope")
        require(all(digest(scripts[n].encode())==v for n,v in frozen.items()),"nonland 213 scripts changed")
        subset=[r for r in rows if r[2] in frozen]
        omitted=sum(1 for n,k,v in outside if n in frozen and catalog[n]["status"]=="active")
        require(len(subset)==213 and sum(len(r[4].split("、")) for r in subset)+omitted==621,"printing count")
        with (scope/"nonland-213.csv").open("w",encoding="utf-8-sig",newline="") as f:
            w=csv.writer(f)
            w.writerow(["状态","中文名","英文名","接入批次","印刷数","印刷编号","通过的引擎测试或待验证内容"])
            for state,zh,name,batch,code,*_,detail,gap in sorted(subset,key=lambda r:(r[0],r[2])):
                w.writerow([state,zh,name,batch,len(code.split("、")),code,detail])
        accepted=[r for r in subset if r[0]=="SA"]
        print(dict(scope=213,admitted=len(accepted),prints=sum(len(r[4].split("、")) for r in accepted),
                   excluded=omitted,remaining=len(subset)-len(accepted)))
    with (scope/"coverage.csv").open("w",encoding="utf-8-sig",newline="") as f:
        w=csv.writer(f)
        w.writerow(["接入状态","中文名","英文名","批次","印刷编号","关键词","初测操作分支","推进至第8回合","专项证据或待验证项","首个未覆盖项"])
        w.writerows(rows)
    print(dict(scope=len(names),branches=branches,advanced=advanced,admitted=active,
               prints=len(records),remaining=len(names)-active,draft=len(draft),
               other=len(names)-active-len(draft)))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base",type=int)
    parser.add_argument("current",type=int)
    parser.add_argument("scope",type=Path)
    parser.add_argument("--replays",type=Path,help="Verify all admitted printing receipts against both installed workers")
    args=parser.parse_args()
    audit(args.base,args.current,args.scope,args.replays)
