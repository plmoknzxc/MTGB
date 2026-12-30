"""Compile complete, ordered SA checks from reusable, separately parsed entry points.

A program only earns native evidence. Interactions, combat and localization are
separate gates. Never substitute one card's successful result for another's.
"""
from collections import defaultdict
from copy import deepcopy
from itertools import combinations, product
import re
import subprocess
import json

from quantity_plan import fields

WITNESSES = {
    "Wizard.YouCtrl":"Fugitive Wizard", "Dragon.YouCtrl":"Scion of Ugin",
    "Kithkin.YouCtrl":"Amrou Kithkin", "Vampire.YouCtrl":"Vampire Noble",
    "Otter.YouCtrl":"Sledding Otter-Penguin", "Vehicle.YouCtrl":"Sleek Schooner",
    "Creature.YouCtrl+withFlying":"Storm Crow", "Artifact.Creature+YouCtrl":"Memnite",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def discount(line):
    d = fields(line[2:])
    desc = d.pop("Description","")
    n = d.pop("Amount","")
    require(n in tuple("123456789") and "{"+n+"}" in desc, "动态或未知减费")
    condition = d.pop("IsPresent",None)
    if condition:
        require(condition in WITNESSES, "减费检查 "+condition)
        gate = dict(witness=WITNESSES[condition])
    else:
        require(d.pop("ValidTarget",None)=="Creature.tapped", "减费目标或事件")
        gate = dict(tapped=True)
    require(d==dict(Mode="ReduceCost", ValidCard="Card.Self", Type="Spell", EffectZone="All"),
            "其他减费条件")
    return desc,dict(amount=int(n),**gate)


def compile_program(decoded, lab):
    lines,defs,nodes,roots,extras=decoded
    require(roots,"没有可执行的咒语、触发或启动入口")
    require(lines[0].startswith("Name:") and lines[1].startswith("ManaCost:")
            and lines[-1].startswith("Oracle:"), "缺少固定牌面")
    name,cost=lines[0][5:],lines[1][9:]
    require(lab.COST.fullmatch(cost) and "X" not in cost,"施放费用")
    body=bool(re.fullmatch(r"Types:(Legendary )?(Artifact )?Creature .+",lines[2]))
    require(body or lines[2] in ("Types:Instant","Types:Sorcery"),"尚未覆盖的牌类别")
    require(len(lines)==4+int(body)+len(extras)+len(roots)+len(defs),"重复或未知牌面")
    keys=[]
    gate=None
    expected=[]
    for line in extras:
        if body and line.startswith("K:") and line[2:] in lab.KEYS:
            keys.append(line[2:])
        elif line.startswith("S:Mode$ ReduceCost | ") and gate is None:
            desc,gate=discount(line)
            expected.append(desc)
        else:
            raise ValueError("未覆盖附加入口 "+line.partition(" | ")[0])
    require(len(set(keys))==len(keys),"重复关键词")
    if keys:
        expected.insert(0,", ".join([keys[0]]+[k.lower() for k in keys[1:]]))
    plans={p["line"]-1:p for p in lab.contexts(decoded)}
    require(set(plans)==set(roots),"存在未覆盖的异能入口")
    visited=set()
    sequence=[]
    for i in roots:
        p=plans[i]
        require("driver" not in p and not p.get("payment"),"需其他事件或费用组合")
        raw=lines[i]
        if raw.startswith("T:"):
            event=fields(raw[2:])
            ref=event["Execute"]
            expected.append(event.get("TriggerDescription",""))
        else:
            ref=i
        _,used,words=lab.chain(ref,defs,nodes)
        visited.update(used)
        if p["metric"]:
            visited.add("X")
        if p["activation"]:
            price=fields(raw[2:])["Cost"].split()
            require(words and (not p["tap"] or "Haste" in keys)
                    and price==p["cost"].split()+(["T"] if p["tap"] else []),"横置或其他启动费用")
            words[0]="".join("{"+v+"}" for v in p["cost"].split())+(", {T}" if p["tap"] else "")+": "+words[0]
        expected.extend(words)
        sequence.append(p)
    require(set(nodes)<=visited and set(defs)-visited<=
            {k for k,v in defs.items() if k=="PlayMain1" and v=="TRUE"}, "存在未核验的定义")
    def normalized(s):
        return " ".join(s.replace("CARDNAME",name).replace("NICKNAME",name.partition(",")[0])
                        .replace(r"\n"," ").split())
    require(all(expected) and normalized(" ".join(expected))==normalized(lines[-1][7:]),
            "组合说明与牌面不一致")
    sequence.sort(key=lambda p:p["activation"])
    cast=[p for p in sequence if not p["activation"]]
    actions=[p for p in sequence if p["activation"]]
    require(len(cast)<=1 and (not actions or body) and
            (len(sequence)>1 or keys or gate),"不适用组合")
    if gate:
        require(cost.split()[0].isdigit() and int(cost.split()[0])>=gate["amount"],"减费超出通用费用")
        require(len(sequence)==1 and len(cast)==1 and not cast[0]["metric"]
                and not any(o["op"]=="PumpAll" for o in cast[0]["ops"]),"减费组合仍有交互")
    require(all(p.get("activation") or p["body"]==lines[p["line"]-1].startswith("T:") for p in sequence),
            "错误的施放入口")
    if actions:
        require(len(actions)==1 and not gate,"启动顺序未覆盖")
        if not cast:
            sequence.insert(0,dict(name=name, cost=cost, body=True, plain=True,
                                   ops=[],target="",metric="",amount="",mode="context"))
    return dict(mode="original",name=name,cost=cost,body=body,metric="",target="",
                ops=[o for step in sequence for o in step["ops"]],program=sequence,
                keywords=keys,discount=gate)


def discounts(sample, gate):
    # Controls have the same enabler on the opponent's side or tap the
    # non-target. Pay exactly the minimum and reject one generic mana less.
    for enabled in (False,True):
        s=deepcopy(sample)
        me,them=s["fixture"]["players"]
        if "witness" in gate:
            (me if enabled else them)["battlefield"].append(gate["witness"])
        else:
            require(s["target"] in ("mine","foe"),"横置减费目标")
            selected=s.get("object",{}).get("title","Gigantosaurus")
            if enabled:
                s["preTap"]="target"
                if selected=="Gigantosaurus":
                    s["pieces"][s["target"]]["tapped"]=True
            else:
                s["preTap"]="foe" if s["target"]=="mine" else "mine"
                s["pieces"][s["preTap"]]["tapped"]=True
            enabled=enabled and selected=="Gigantosaurus"
            if enabled and "object" in s:
                s["object"]["tapped"]=True
        if enabled:
            for _ in range(gate["amount"]):
                require("Plains" in me["battlefield"],"通用费用不足")
                me["battlefield"].remove("Plains")
        s["checkMinimum"]=True
        s["reduced"]=enabled
        yield s


def join(first, second, steps, count, lab):
    # Model the second action against the first action's output, in the same
    # game. Reject unmodeled read-after-write dependencies instead of resetting.
    left,right=steps
    require(not first["expiry"] and not left["metric"] and not first.get("object") and
            not second.get("object") and not second.get("created"),"多步目标或持续状态")
    require(all(x["op"] in ("Draw","GainLife","LoseLife","DealDamage","Token") and
                x["scope"] in ("me","them") for x in left["ops"]), "进场后对象仍有变化")
    require(not right["metric"] or right["amount"]=="Valid Artifact.YouCtrl","启动依赖其他区域")
    require(right["target"] in ("","enemy","body") and all(
        (x["op"]=="Pump" and x["scope"] in ("body","source")) or
        (x["op"] in ("Draw","GainLife","LoseLife","DealDamage") and x["scope"] in ("enemy","me","them")
         and x["n"].isdigit()) for x in right["ops"]), "双端启动效果未覆盖")
    before=deepcopy(first)
    own=before["fixture"]["players"][0]["battlefield"]
    support=second["fixture"]["players"][0]["battlefield"].copy()
    support.remove(right["name"])
    support.remove("Gigantosaurus")
    own.extend(support)
    bonus=second["fixture"]["players"][1]["battlefield"][1:]
    before["fixture"]["players"][1]["battlefield"].extend(bonus)
    after=deepcopy(second)
    if "created" in before:
        token=before["created"]
        if right["metric"]=="artifacts" and token["seat"]==0 and "_a_" in token["key"]:
            after=lab.example(right,second["target"],count+token["n"])
        after["created"]=token
    for i,start in enumerate(([50,0,48,0,0],[50,0,48,2,0])):
        after["players"][i]=[a+b-c for a,b,c in zip(before["players"][i],after["players"][i],start)]
    return [before,after]


def activation_pairs(paths):
    # Other entries still have to be verified. Each pair is a partial witness,
    # indexed by the actual ability slots, never by the filtered candidate list.
    eligible=[p for p in paths if p.get("activation") and p["body"] and not p["metric"]
              and not p["tap"] and all(op["op"] in ("Pump","PumpAll","PutCounter","GainLife","Draw","LoseLife")
                                       for op in p["ops"])]
    for a,b in combinations(eligible,2):
        for first,second in ((a,b),(b,a)):
            yield dict(name=a["name"],program=[first,second],mode="context",pair=True,
                       ops=first["ops"]+second["ops"],target="",metric="",body=True,
                       roots=[first["line"],second["line"]])


def pair_samples(steps,lab):
    for a,b in product(*(lab.samples(step) for step in steps)):
        first,second=deepcopy(a),deepcopy(b)
        require(not first.get("object") and not second.get("object"),"额外目标")
        own=first["fixture"]["players"][0]["battlefield"]
        support=second["fixture"]["players"][0]["battlefield"].copy()
        support.remove(steps[0]["name"])
        support.remove("Gigantosaurus")
        own.extend(support)
        second["expiry"] |= first["expiry"]
        first["expiry"]=False
        for i,start in enumerate(([50,0,48,0,0],[50,0,48,2,0])):
            second["players"][i]=[x+y-z for x,y,z in zip(a["players"][i],b["players"][i],start)]
        for key,prev in first["pieces"].items():
            cur=second["pieces"][key]
            require(prev["zone"]==cur["zone"]=="Battlefield","连续启动导致对象离场")
            cur["counters"]+=prev["counters"]
            cur["keys"].update(prev["keys"])
            for j in (0,1):
                cur["pt"][j]+=prev["pt"][j]-prev["end"][j]+prev["counters"]
                cur["end"][j]+=prev["counters"]
            require(cur["pt"][1]>0,"连续启动导致生物死亡")
        yield wrap([first,second])


def samples(plan,lab):
    steps=[dict(p,script=plan["script"]) for p in plan["program"]]
    if plan.get("pair"):
        yield from pair_samples(steps,lab)
        return
    first=steps[0]
    for s in lab.samples(first):
        if plan["discount"]:
            for priced in discounts(s,plan["discount"]):
                yield wrap([priced])
        elif len(steps)==1:
            yield wrap([s])
        else:
            second=steps[1]
            for v in lab.samples(second):
                count=v["fixture"]["players"][0]["battlefield"].count("Bone Saw")
                yield wrap(join(s,v,steps,count,lab))


def wrap(sequence):
    fixture=sequence[0]["fixture"]
    return dict(fixture=fixture,steps=[{k:v for k,v in s.items() if k!="fixture"} for s in sequence])


def family(line, definitions):
    """Bucket a source directive for triage only. Never use the bucket as proof."""
    tag, _, raw = line.partition(":")
    if tag == "K":
        return "K:" + raw.partition(":")[0].partition(" ")[0]
    if tag in ("A","T","S","R"):
        label = tag + ":" + raw.partition(" | ")[0]
        if tag == "T":
            ref = re.search(r"(?:^| \| )Execute\$ ([^| ]+)", raw)
            if ref:
                label += " → " + definitions.get(ref[1], "?").partition(" | ")[0]
        return label
    return "其他指令 " + tag[:50]


def boundary(line, definitions):
    """Expose effect, source, destination and targeting; group hints are never executable plans."""
    tag,_,raw = line.partition(":")
    if tag not in ("A","S","R","T"):
        return ""
    try:
        props = fields(raw)
        if tag=="T":
            props = fields(definitions.get(props.get("Execute"),""))
    except ValueError:
        return "字段待核对"
    parts = []
    if "Choices" in props:
        modes = [definitions.get(k.strip(),"?").partition(" | ")[0].removeprefix("DB$ ")
                 for k in props["Choices"].split(",")]
        parts.append("选项="+" / ".join(modes))
    if "Origin" in props or "Destination" in props:
        parts.append(props.get("Origin","?")+" → "+props.get("Destination","?"))
    for k in ("ValidTgts","ChangeType","Defined","ValidCards","Affected","TokenScript","ValidTarget","IsPresent",
              "ValidCard","TargetMin","TargetMax","CharmNum","MinCharmNum","CanRepeatModes"):
        if k in props:
            parts.append(k+"="+props[k])
    if "SubAbility" in props:
        parts.append("后续="+definitions.get(props["SubAbility"],"?").partition(" | ")[0])
    return " · ".join(parts) or "其他条件"


def diagnose(folder, rows, cases, results, scripts, write_rows):
    """Count parents once per family. Keep slots and directed interactions separate."""
    groups = defaultdict(set)
    only = defaultdict(set)
    branches = defaultdict(set)
    detail, programs = [], []
    for key,case in sorted(cases.items()):
        p = case["plan"]
        if "program" not in p:
            continue
        r = results[key]
        programs.append(dict(英文名=p["name"],类型="局部顺序" if p.get("pair") else "完整组合",
            入口行=" → ".join(str(step.get("line","施放")) for step in p["program"]),
            结算=" → ".join(op["op"] for op in p["ops"]),场景=len(case["samples"]),
            完成=r["done"],异常=r["error"] or "",用例=key))
    for name,row in rows.items():
        if not row["fingerprint"] or "印刷或脚本映射" in row["blockers"]:
            continue
        if row["complete"] and all(results[k]["error"] is None for k in
                [row["complete"]] + [item["id"] for item in row["links"]]):
            continue
        passed = {cases[k]["plan"].get("line") for k in row["real"]
                  if results[k]["error"] is None and not cases[k]["plan"].get("pair")}
        lines = scripts[name].splitlines()
        definitions = {s.split(":",2)[1]:s.split(":",2)[2] for s in lines
                       if s.startswith("SVar:") and s.count(":")>=2}
        missing = [(i, family(s,definitions)) for i,s in enumerate(lines,1)
                   if i not in passed and s.partition(":")[0] not in
                   ("Name","Types","ManaCost","PT","Oracle","SVar")]
        # Repeated entries in one family still count as multiple missing slots.
        if not missing:
            missing = [(0,"整牌组合或牌面复核")]
        for i,label in missing:
            groups[label].add(name)
            if len(missing)==1:
                only[label].add(name)
            signature = boundary(lines[i-1],definitions) if i else ""
            if signature and len(missing)==1:
                branches[label,signature].add(name)
            detail.append(dict(英文名=name,脚本行=i,待验证入口=label,分支=signature,本牌待核入口数=len(missing),
                               首项原因=next(iter(row["blockers"]),"检查异常")))
    ranking = [dict(待验证入口=k,仅此一项的牌名数=len(only[k]),涉及牌名数=len(groups[k]),
                    示例=" / ".join(sorted(only[k] or groups[k])[:3]))
               for k in sorted(groups,key=lambda k:(-len(only[k]),-len(groups[k]),k))]
    shortlist = [dict(待验证入口=k[0],分支=k[1],牌名数=len(names),示例=" / ".join(sorted(names)[:3]))
                 for k,names in sorted(branches.items(),key=lambda item:(-len(item[1]),item[0]))]
    for title,items in [("按机制排查",ranking),("单入口分支",shortlist),("逐入口缺口",detail),("组合验证",programs)]:
        path = folder/(title+".csv")
        if items:
            write_rows(path, items)
        else:
            path.write_text("",encoding="utf-8-sig")


def counterexamples(case):
    """Mutate one observable at a time. Pin the assertion, not just any crash."""
    p = case["plan"]
    for i,step in enumerate(p["program"]):
        def variant(index=0):
            data = deepcopy({"plan":p,"samples":[case["samples"][index]]})
            return data, data["samples"][0]["steps"][i]
        bad,expected = variant()
        expected["players"][0][0] += 1
        yield f"{i+1}:life","player 0",bad
        if step.get("activation"):
            bad,_ = variant()
            bad["plan"]["program"][i]["actionIndex"] = 9999
            yield f"{i+1}:slot","activation unavailable",bad
        if p.get("discount"):
            index = next(j for j,s in enumerate(case["samples"]) if s["steps"][i]["reduced"])
            bad,_ = variant(index)
            bad["samples"][0]["fixture"]["players"][0]["battlefield"].insert(0,"Plains")
            yield "cost","cast with one mana missing",bad
        if i and step["metric"]=="artifacts" and case["samples"][0]["steps"][0].get("created"):
            bad,expected = variant()
            key = "source" if step["target"]=="" else expected["target"]
            expected["pieces"][key]["pt"][0] -= 1
            yield "artifact count","size "+key,bad
        expected = case["samples"][0]["steps"][i]
        if not p.get("pair") and expected["expiry"]:
            for word in p["keywords"]:
                if word in expected["pieces"]["source"]["keys"]:
                    bad,_ = variant()
                    bad["plan"]["script"] = "\n".join(line for line in p["script"].splitlines()
                                                       if line!="K:"+word)
                    yield "intrinsic "+word,"missing keyword "+json.dumps(word),bad
                if word in expected["pieces"]["mine"]["keys"] and "KW$ "+word in p["script"]:
                    bad,_ = variant()
                    bad["plan"]["script"] = p["script"].replace("KW$ "+word, "KW$ Reach" if word!="Reach" else "KW$ Flying")
                    yield "grant "+word,"keyword "+word,bad


def verify_controls(folder, runner, cases, results, encode):
    witnesses = {}
    for key,case in cases.items():
        if "program" not in case["plan"] or results[key]["error"] is not None:
            continue
        for label,reason,data in counterexamples(case):
            ident = key+":"+label
            require(ident not in witnesses,"重复反例")
            witnesses[ident] = (dict(data,id=ident), reason)
    if not witnesses:
        return
    path = folder/"controls.jsonl"
    path.write_bytes(b"".join(encode(v)+b"\n" for v,_ in witnesses.values()))
    run = subprocess.run([runner,path],capture_output=True,check=True,timeout=300)
    checks = [json.loads(line) for line in run.stdout.splitlines()]
    require([r["id"] for r in checks]==list(witnesses),"反例缺失或乱序")
    failures = [r for r in checks if r["done"]!=0 or witnesses[r["id"]][1] not in (r["error"] or "")]
    (folder/"controls.json").write_bytes(encode(dict(checked=len(checks),failures=failures,results=checks)))
    require(not failures,"反例未被预期断言拦截 "+str(failures[:2]))
    print("negative controls",len(checks))


