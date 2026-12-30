"""Generate test plans for scalar effects, without editing admission files."""
from collections import Counter
import argparse
import hashlib
import json
from pathlib import Path
import re

from review_groups import write_rows


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def fields(line):
    data = {}
    for piece in line.split(" | "):
        key, sep, value = piece.partition("$ ")
        if not sep or not value or key in data:
            raise ValueError("字段重复或未识别")
        data[key] = value
    return data


def factor(raw):
    source, _, op = raw.partition("/")
    if source == "Domain":
        selector = "domain"
    elif source in ("ValidHand Card.YouOwn", "CardsInYourHand"):
        selector = "hand"
    elif source == "YourLifeTotal":
        selector = "life"
    else:
        match = re.fullmatch(r"Valid(Graveyard)? ([A-Za-z]+)(?:\.(YouCtrl|YouOwn|OppCtrl|Green|Other))?", source)
        if not match:
            raise ValueError("计数区域或限定条件")
        grave, noun, owner = match.groups()
        if grave:
            if owner not in (None, "YouOwn") or noun not in "Artifact Creature Card Permanent Instant Sorcery Enchantment Land".split():
                raise ValueError("坟墓场筛选")
            selector = ("yard" if owner else "yards") + "." + noun
        else:
            if noun not in ("Creature Land Artifact Equipment Forest Plains Swamp Mountain Island Gate Desert "
                            "Goblin Elf Zombie Bird Illusion Rat Vampire Spirit Human Wizard").split():
                raise ValueError("战场类别")
            if owner == "Green" and noun != "Creature" or owner == "Other" and noun != "Rat":
                raise ValueError("特殊筛选")
            scope = {None:"all", "YouCtrl":"own", "OppCtrl":"enemy", "Green":"green", "Other":"other"}
            if owner not in scope:
                raise ValueError("区域所有者")
            selector = scope[owner] + "." + noun
    if op not in ("", "Times.2", "Times.3", "Plus.1", "Plus.2"):
        raise ValueError("计数算式")
    return selector + "." + (op.replace(".", "") or "base")


def effect(node, event):
    operation = node.pop({"cast":"SP", "enter":"DB", "static":"Mode"}[event], None)
    node.pop("TgtPrompt", None)
    if event == "static":
        if operation == "ReduceCost" and node == dict(ValidCard="Card.Self", Type="Spell", Amount="X", EffectZone="All"):
            return "discount"
        if operation != "Continuous" or node.pop("Affected", "Card.Self") != "Card.Self":
            raise ValueError("持续效应范围")
        mode = "set" if node.pop("CharacteristicDefining", None) == "True" else "add"
        pt = [node.pop(mode.title()+key, "0") for key in ("Power", "Toughness")]
        if node or not set(pt) <= {"X", "+X", "-X", "0"} or pt == ["0","0"]:
            raise ValueError("持续效应复合条件")
        return mode + "." + ".".join(pt)
    target = node.pop("ValidTgts", None)
    who = node.pop("Defined", None)
    if target and who:
        raise ValueError("复合目标")
    if operation in {"GainLife","LoseLife","Draw","DealDamage"}:
        amount = {"Draw":"NumCards","DealDamage":"NumDmg"}.get(operation,"LifeAmount")
        if node != {amount:"X"}:
            raise ValueError("数量或后续效果")
        if not target and who in (None,"You") and operation in ("GainLife","Draw"):
            return operation+".self"
        if target == "Player" and operation == "GainLife":
            return "GainLife.player"
        if not target and who in ("Opponent","Player.Opponent") and operation in ("LoseLife","DealDamage"):
            return operation+".other"
        if target == "Opponent" and operation in ("LoseLife","DealDamage"):
            return operation+".enemy"
        if operation == "DealDamage" and target in ("Any","Creature","Creature.OppCtrl"):
            return "DealDamage." + {"Any":"any","Creature":"body","Creature.OppCtrl":"foe"}[target]
    if operation == "Mana" and not target and not who and node.get("Produced") in ("B","R") and node == dict(Produced=node["Produced"],Amount="X"):
        return "mana."+node["Produced"]
    if operation in ("Pump","PumpAll") and not who:
        mass = operation == "PumpAll"
        selector = node.pop("ValidCards", None) if mass else target
        if selector not in ("Creature","Creature.YouCtrl","Creature.OppCtrl") or mass and target:
            raise ValueError("修正目标")
        buff = node.pop("KW", "none")
        pt = [node.pop(key, "0") for key in ("NumAtt","NumDef")]
        if node or buff not in ("none","Reach","Trample","Vigilance") or not set(pt) <= {"X","+X","-X","0"} or pt==["0","0"]:
            raise ValueError("临时修正附属效果")
        kind = {"Creature":"body","Creature.YouCtrl":"ally","Creature.OppCtrl":"foe"}[selector]
        return ".".join(["team" if mass else "pump", kind, *pt, buff])
    if operation == "DamageAll" and not who and not target and node == dict(ValidCards="Creature",NumDmg="X"):
        return "sweep"
    raise ValueError("效果或目标需独立夹具")


def check_wording(lines, description, keys, metric, event, op):
    """Require a printed counterpart to each keyword, count, operation and modifier."""
    name = lines[0][5:]
    rule = lines[-1][7:]
    description = description.replace("CARDNAME", name)
    if not description or rule.count(description) != 1:
        raise ValueError("牌面与效果说明不一致")
    rest = rule.replace(description, "").replace(r"\n", ",")
    rest = re.sub(r"\s*\([^()]*\)", "", rest)
    if Counter(t.strip().lower() for t in re.split("[,;]",rest) if t.strip()) != Counter(k.lower() for k in keys):
        raise ValueError("牌面有遗漏或多余的关键词")
    text = description.lower()
    selector, math = metric.rsplit(".",1)
    if selector == "domain":
        phrase = r"basic land types? among lands you control"
    elif selector == "hand":
        phrase = r"cards? in your hand"
    elif selector == "life":
        phrase = "your life total"
    else:
        scope,noun = selector.lower().split(".")
        if scope in ("yard","yards"):
            phrase = ("" if noun=="card" else noun+" ") + "cards? in " + (
                "your graveyard" if scope=="yard" else "all graveyards")
        else:
            label = {"elf":"(?:elf|elves)","equipment":"equipment","plains":"plains"}.get(noun,noun+"s?")
            phrase = {"other":"other ","green":"green "}.get(scope,"") + label + {
                "own":" you control","enemy":" your opponents control"}.get(scope," on the battlefield")
    if not re.search(r"\b"+phrase+r"\b",text):
        raise ValueError("计数范围与牌面不符")
    printed_math = "base"
    if re.search(r"\b(?:1 plus the number|x plus 1)\b", text):
        printed_math = "Plus1"
    elif "-2/-2" in text and "additional -1/-1" in text:
        printed_math = "Plus2"
    elif match := re.search(r"(\d+) life for each", text):
        if match[1] != "1":
            printed_math = "Times"+match[1]
    if math != printed_math:
        raise ValueError("计数系数与牌面不符")
    if event=="enter" and not re.search(r"\bwhen .+ enters,", text):
        raise ValueError("进场时机与牌面不符")
    kind,*params = op.split(".")
    required = {"Draw":"draw a card","DealDamage":"damage","sweep":"damage to each creature",
                "GainLife":"gain","LoseLife":"loses","discount":"costs {1} less"}
    if kind in required and required[kind] not in text:
        raise ValueError("动作与牌面不符")
    if kind=="mana" and "add {"+params[0].lower()+"}" not in text:
        raise ValueError("法术力颜色与牌面不符")
    if kind=="set":
        pair = ["power","toughness"]
        if any((part!="0")!=(word in text) for part,word in zip(params,pair)):
            raise ValueError("特征定义与牌面不符")
    if kind in ("add","pump","team"):
        power,toughness = params[:2] if kind=="add" else params[1:3]
        normalized = lambda part: "+0" if part=="0" else "-x" if part=="-X" else "+x"
        delta = normalized(power)+"/"+normalized(toughness)
        if delta not in text and delta.replace("x","1") not in text:
            raise ValueError("攻防变化与牌面不符")
        if kind!="add":
            if "until end of turn" not in text or (kind=="pump") != ("target creature" in text):
                raise ValueError("目标或持续时间与牌面不符")
            for kw in ("Trample","Reach","Vigilance"):
                if (kw==params[-1]) != (kw.lower() in text):
                    raise ValueError("临时异能与牌面不符")


def propose(script):
    lines = script.strip().splitlines()
    if not re.fullmatch(r"ManaCost:(?:\d+ )?(?:[WUBRG] )*[WUBRG]|ManaCost:\d+", lines[1]):
        raise ValueError("特殊施放费用")
    body = "Creature" in lines[2][6:].split()
    if not body and not re.fullmatch(r"Types:(?:Instant|Sorcery)(?: Arcane)?", lines[2]):
        raise ValueError("其他永久物")
    if body and not re.fullmatch(r"PT:[0-9*+]+/[0-9*+]+",lines[3]):
        raise ValueError("特殊身材")
    if not lines[-1].startswith("Oracle:"):
        raise ValueError("缺规则文字")
    acts = {}
    keys = []
    for line in lines[4 if body else 3:-1]:
        k, _, value = line.partition(":")
        if k == "K" and body and value in "Flying Vigilance Haste Trample Deathtouch Lifelink Hexproof Defender Reach Menace Flash".split()+["First Strike","Double Strike"]:
            keys.append(value)
            continue
        if k == "SVar":
            name, _, value = value.partition(":")
            k += ":"+name
        if k in acts:
            raise ValueError("重复或多条异能")
        acts[k] = value
    value = acts.pop("SVar:X", "")
    if not value.startswith("Count$"):
        raise ValueError("计数定义")
    metric = factor(value[6:])
    if "T" in acts and body:
        event = "enter"
        trigger = fields(acts.pop("T"))
        ref = trigger.pop("Execute", "")
        description = trigger.pop("TriggerDescription", "")
        if trigger != dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",ValidCard="Card.Self"):
            raise ValueError("其他触发时机或可选效果")
        node = fields(acts.pop("SVar:"+ref, ""))
    else:
        event = "static" if body else "cast"
        node = fields(acts.pop("S" if body else "A", ""))
        description = node.pop("Description" if body else "SpellDescription","")
    if acts or len(set(keys)) != len(keys):
        raise ValueError("存在未验证的组件")
    op = effect(node,event)
    check_wording(lines,description,keys,metric,event,op)
    return ["qty:"+metric+":"+event+"."+op]


def scan(base, number, engine):
    from catalog import load_sources
    from probe_batch import inventory
    import mechanic_plan
    from modular import localized
    baseline = base / f"batch{number-1}"
    out = base / f"wave{number}"
    out.mkdir(parents=True,exist_ok=True)
    rev,scripts,*_ = load_sources(engine)
    cards = inventory(baseline,rev)
    witnesses = {}
    for c in cards:
        if c["status"] == "active" and c["cases"] and len(scripts.get(c["name"],()))==1:
            for component in mechanic_plan.split(scripts[c["name"]][0]) or ():
                witnesses.setdefault(component,c["name"])
    stats = Counter()
    proposals = {}
    rows = []
    for c in cards:
        n = c["name"]
        if c["status"] != "candidate":
            continue
        script, = scripts[n]
        if digest(script) != c["script_sha256"]:
            raise ValueError("Source changed: "+n)
        pieces = mechanic_plan.split(script) or ()
        peers = sorted({witnesses[k] for k in pieces if k in witnesses})
        reason = "未匹配本轮计数机制"
        if "SVar:X:Count$" in script:
            try:
                paths = propose(script)
                if not re.search("[一-龥]", localized().get(n,"")):
                    raise ValueError("缺中文说明")
                proposals[n] = [digest(script),paths]
                reason = "待验证"
            except ValueError as ex:
                reason = str(ex)
        stats[reason] += 1
        rows.append(dict(英文名=n, 中文名=c["zh"], 脚本指纹=c["script_sha256"], 结果=reason,
                         结构解析="已拆分" if pieces else "需扩展", 组件数=len(pieces),可参照组件数=sum(k in witnesses for k in pieces),
                         参照牌="; ".join(peers), 路径="; ".join(proposals[n][1]) if n in proposals else ""))
    write_rows(out/"scan.csv",rows)
    (out/"proposals.json").write_text(json.dumps(proposals,ensure_ascii=False,sort_keys=True,indent=2),encoding="utf8")
    print(len(rows),len(proposals),stats.most_common(4))


def report(base, number):
    """Account for each candidate once, using receipts rather than planner status."""
    from review_queue import verify_passed
    from probe_batch import inventory
    from review_groups import read_rows
    load = lambda p: json.loads(p.read_bytes())
    out = base / f"batch{number}"
    wave = base / f"wave{number}"
    trial = load(out/"trial.json")
    previous = base / f"batch{number-1}"
    cards = inventory(previous,trial["engine"])
    current = {r["name"]:r for r in inventory(out,trial["engine"])}
    original = {r["name"]:r for r in cards if r["status"]=="candidate"}
    scan_rows = read_rows(wave/"scan.csv")
    plans = load(wave/"proposals.json")
    old = load(previous/"trial.json")
    delta = trial["cards"].keys() - old["cards"].keys()
    if (len(scan_rows)!=len(original) or {r["英文名"] for r in scan_rows}!=original.keys()
            or not old["cards"].items() <= trial["cards"].items() or not delta <= plans.keys()
            or {r["英文名"] for r in scan_rows if r["结果"]=="待验证"}!=plans.keys()):
        raise ValueError("Stale scan or batch identity")
    passed, deferred = [], []
    for row in scan_rows:
        name = row["英文名"]
        c = original[name]
        if (row["脚本指纹"]!=c["script_sha256"] or current[name]["script_sha256"]!=row["脚本指纹"]
                or (name in delta) != (current[name]["status"]=="active")):
            raise ValueError("Changed card: "+name)
        keys = sorted(k for k,v in c["prints"].items() if v=="outside_batch")
        row.update(候选印刷标识="; ".join(keys))
        if name in delta:
            if plans[name]!=[row["脚本指纹"],trial["checks"][name]["paths"]]:
                raise ValueError("Unverified path: "+name)
            row["结果"]="已接入"
            passed.append(row)
        else:
            if name in plans:
                row["结果"]="候选未通过或未纳入本批"
            row.update(引擎="Forge")
            deferred.append(row)
    proofs = verify_passed(base,number,passed,trial)
    for r in scan_rows:
        if r["英文名"] not in delta:
            r.update(专项验证="未完成",待验证项=r["结果"],后续处理="单独处理",受检帧数="",效果用例="",新增印刷数=0,核验路径="")
    prefix = f"第{number}批"
    write_rows(out/(prefix+"逐牌核验.csv"),passed)
    blocked = [r for r in deferred if r["结果"]!="未匹配本轮计数机制"]
    if blocked:
        # References guide the next fixture, never admission. Keep failed trials first.
        def follow_up(row):
            if row["英文名"] in plans:
                return 0, "单独复现未接入的候选"
            if row["结构解析"] != "已拆分":
                return 4, "先补脚本解析"
            gap = int(row["组件数"]) - int(row["可参照组件数"])
            if gap == 0:
                return 1, "核对已有参照，补组合验证"
            if gap == 1:
                return 2, "补一项组件参照及组合验证"
            return 3, "补多项组件参照及组合验证"

        for row in blocked:
            row["后续处理"] = follow_up(row)[1]
        blocked.sort(key=lambda r:(follow_up(r)[0],r["结果"],r["英文名"]))
        write_rows(out/(prefix+"计数例外.csv"),blocked)
    write_rows(out/(prefix+"全部候选.csv"),scan_rows)
    print(len(passed),"admitted,",len(proofs),"printings,",len(blocked),"exceptions,",len(deferred)-len(blocked),"outside family")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("number",type=int)
    parser.add_argument("engine",type=Path)
    parser.add_argument("--report",action="store_true")
    args = parser.parse_args()
    base = Path(".tools/sa-plan")
    scan(base,args.number,args.engine)
    if args.report:
        report(base,args.number)
