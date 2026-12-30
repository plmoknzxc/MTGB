"""Compile closed effect chains into reproducible SA tests. No admission writes."""
from collections import Counter, defaultdict
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import compose_cases
from quantity_plan import fields
from review_groups import write_rows

HERE = Path(__file__).resolve().parent
BASE = Path(".tools/sa-plan")
COST = re.compile(r"(?:X )?(?:\d+ )?(?:[WUBRG] )*[WUBRG]|(?:X )?\d+|X")
TARGET = {"Creature": "body", "Creature.YouCtrl": "ally", "Creature.OppCtrl": "foe",
          "Player": "player", "Player.Opponent": "enemy", "Opponent": "enemy", "Any": "any"}
# Positive witnesses for every arm of a union, plus a permanent outside the filter.
OBJECTS = {"Artifact":"Bone Saw", "Land":"Forest", "Enchantment":"Fervor",
           "Creature":"Gigantosaurus", "Creature.withFlying":"Ornithopter"}
FILTERS = {v:v.split(",") for v in (
    "Land","Artifact","Enchantment","Creature.withFlying","Artifact,Enchantment",
    "Artifact,Land","Artifact,Creature","Creature,Artifact","Creature,Enchantment",
    "Artifact,Creature,Enchantment","Artifact,Enchantment,Creature")}
FILTERS["Permanent.nonLand"] = ["Creature","Artifact","Enchantment"]
TARGET.update({v:v for v in FILTERS})
EITHER = "Sac<1/Artifact;Creature/artifact or creature>"
EXTRA = {EITHER:("Bone Saw","sacrifice an artifact or creature"),
         "Sac<1/Creature>":("Runeclaw Bear","sacrifice a creature"),
         "Sac<1/Artifact>":("Bone Saw","sacrifice an artifact"),
         "Sac<1/Land>":("Forest","sacrifice a land"),
         "Sac<1/Permanent>":("Bone Saw","sacrifice a permanent"),
         "Discard<1/Card>":("Forest","discard a card"),
         "Discard<1/Land>":("Forest","discard a land card")}
KEYS = {"Flying", "Vigilance", "Trample", "Reach", "Haste", "Lifelink", "Menace",
        "Indestructible", "Deathtouch"}
AMOUNTS = {"Draw":"NumCards", "GainLife":"LifeAmount", "LoseLife":"LifeAmount",
           "Mill":"NumCards", "DealDamage":"NumDmg", "PutCounter":"CounterNum"}
COUNTS = {
    "xPaid":"paid", "Valid Creature.YouCtrl":"creatures", "Valid Creature":"both",
    "Valid Artifact.YouCtrl":"artifacts", "Valid Land.YouCtrl":"lands",
    "CardsInYourHand":"hand", "ValidHand Card.YouOwn":"hand",
    "ValidGraveyard Creature.YouOwn":"dead", "ValidGraveyard Card.YouOwn":"yard",
    "ValidGraveyard Instant.YouOwn,Sorcery.YouOwn":"spells",
    "Valid Creature.OppCtrl":"enemies", "Domain":"domain"
}
LIFE = {"Draw", "GainLife", "LoseLife", "Mill", "DealDamage"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def require(test, reason):
    if not test:
        raise ValueError(reason)


def decode(script):
    """Keep repeated roots distinct. Reject ambiguous and opaque definitions."""
    lines = script.strip().splitlines()
    defs, nodes, roots, extras = {}, {}, [], []
    for i, line in enumerate(lines):
        tag, _, raw = line.partition(":")
        if tag == "SVar":
            ref, _, raw = raw.partition(":")
            require(ref and ref not in defs, "重复或空变量")
            defs[ref] = raw
            if raw.startswith("DB$ "):
                nodes[ref] = raw
        elif tag == "A" and raw.startswith(("AB$ ", "SP$ ")):
            nodes[i] = raw
            roots.append(i)
        elif tag == "T":
            roots.append(i)
        elif tag not in {"Name", "Oracle", "ManaCost", "Types", "PT"}:
            extras.append(line)
    return lines, defs, nodes, roots, extras


def effect(node, op):
    """Express only properties the independent state model checks."""
    require(op in set(AMOUNTS) | {"Pump","PumpAll","ChangeZone","Destroy","Tap","Token"}, "待扩展效果 "+op)
    target = node.pop("ValidTgts", None)
    defined = node.pop("Defined", None)
    require(not (target and defined), "复合目标")
    if target:
        require(target in TARGET, "目标范围 " + target)
        scope = TARGET[target]
    elif defined:
        scope = {"You":"me", "Player.Opponent":"them", "Self":"source",
                 "TargetedController":"controller", "Targeted":"same"}.get(defined)
    else:
        scope = "me" if op in ("Draw", "GainLife") else None
    args = {}
    if op == "Token":
        from scenarios171 import TOKEN_TEMPLATES
        key = node.pop("TokenScript","")
        require(not target and not defined and key in TOKEN_TEMPLATES and
                (key=="c_a_treasure_sac" or re.fullmatch(
                    r"[wubrgc]+_[1-9]_[1-9]_(?:a_)?[a-z]+(?:_warrior|_soldier|_monk)?(?:_flying|_vigilance|_haste)?",key)),
                "未核验衍生物 "+key)
        scope = {"You":"me","Player.Opponent":"them","TargetedController":"controller"}.get(
            node.pop("TokenOwner","You"))
        tapped = node.pop("TokenTapped","False")
        require(tapped in ("True","False"),"衍生物状态")
        args.update(token=key,n=node.pop("TokenAmount","1"),tapped=tapped=="True")
    if op == "PumpAll":
        require(not target and not defined, "群体指定")
        scope = {"Creature":"all", "Creature.YouCtrl":"myTeam",
                 "Creature.OppCtrl":"theirTeam"}.get(node.pop("ValidCards", None))
    if op in LIFE:
        allowed = {"me","them","player","enemy","controller"}
        if op == "DealDamage":
            allowed |= {"foe","ally","body","any","same"}
        require(scope in allowed, "牌手或伤害目标")
    elif scope in FILTERS:
        require(op in ("ChangeZone","Destroy","Tap"),"特殊目标的效果")
    elif op not in ("PumpAll","Token"):
        require(scope in {"body","ally","foe","source","same"}, "非生物或特殊目标")
    require(scope, "未知范围")
    if op == "Token":
        require(args["n"] in tuple("123456789"), "动态衍生物数量")
    elif op in AMOUNTS:
        args["n"] = node.pop(AMOUNTS[op], "")
        if op == "PutCounter":
            require(node.pop("CounterType", "") == "P1P1", "指示物种类")
    elif op in ("Pump", "PumpAll"):
        args["p"] = node.pop("NumAtt", "0")
        args["t"] = node.pop("NumDef", "0")
        keys = node.pop("KW", "").split(" & ") if "KW" in node else []
        require(set(keys) <= KEYS and len(keys) == len(set(keys)), "附加关键词")
        args["keys"] = keys
        require(keys or (args["p"],args["t"]) != ("0","0"), "空修正")
    elif op == "ChangeZone":
        require(node.pop("Origin", "") == "Battlefield", "非战场起点")
        dest = node.pop("Destination", "")
        require(dest in ("Hand","Exile","Graveyard"), "换区去向")
        args["dest"] = dest
    else:
        require(op in {"Destroy","Tap"}, "待扩展效果 " + op)
    for k in ("n","p","t"):
        if k in args:
            require(re.fullmatch(r"[+-]?(?:[0-9]|X)", args[k]), "复合数值")
            require(k != "n" or args[k] in "123456789X", "非正数量")
    require(not node, "附加字段 " + ",".join(sorted(node)))
    return dict(op=op, scope=scope, **args)


def chain(start, defs, nodes, single=False):
    """Follow each SubAbility exactly once, preserving the order of dependent effects."""
    cursor, used, ops, source, words = start, set(), [], [], []
    target, metric, amount = "", "", ""
    extra = {}
    while True:
        require(cursor in nodes and cursor not in used, "断链或循环")
        used.add(cursor)
        d = fields(nodes[cursor])
        origin = next((k for k in ("SP","DB","AB") if k in d), None)
        require(origin and (len(used)==1 or origin=="DB"), "后续类型")
        op = d.pop(origin)
        if origin == "AB":
            d.pop("Cost", None)
        elif origin=="SP" and "Cost" in d:
            raw = d.pop("Cost")
            cost = next((k for k in EXTRA if raw==k or raw.endswith(" "+k)),None)
            prefix = raw[:-len(cost)].strip() if cost else ""
            require(cost in EXTRA and (not prefix or COST.fullmatch(prefix)), "额外费用 "+raw)
            extra.update(payment=cost,printed=prefix)
            d["Cost"] = raw
        desc = d.pop("SpellDescription", "")
        if desc:
            words.append(desc)
        d.pop("TgtPrompt", None)
        link = d.pop("SubAbility", None)
        if "ValidTgts" in d:
            require(not ops, "后续目标需独立交互")
            target = TARGET.get(d["ValidTgts"], "")
        source.append(op + "".join(f" | {k}$ {v}" for k,v in sorted(d.items())))
        if origin=="SP":
            d.pop("Cost",None)
        params = effect(d, op)
        scope = params["scope"]
        if scope in ("same","controller"):
            require(target in ("body","ally","foe") or (scope=="controller" and target in FILTERS), "依赖前序生物目标")
        if any(str(params.get(k,"")).endswith("X") for k in ("n","p","t")):
            raw = defs.get("X", "")
            require(raw.startswith("Count$"), "缺少计数器")
            amount = raw[6:]
            base, _, adjust = amount.partition("/")
            require(base in COUNTS and adjust in ("","Times.2","Times.3","Plus.1","Plus.2"),
                    "计数来源 " + amount)
            metric = COUNTS[base]
        ops.append(params)
        if not link or single:
            break
        cursor = link
    if extra or target in FILTERS or any(o["op"]=="Token" for o in ops):
        require(not metric and sum(o["op"]=="Token" for o in ops)<=1 and
                all(o["op"]!="PumpAll" for o in ops),"复合场景须单独建模")
    return dict(nodes=source, ops=ops, target=target, metric=metric, amount=amount, **extra), used, words


def isolate(plan):
    """A test double for *only* this effect graph, outside the original card."""
    body = any(x["scope"]=="source" for x in plan["ops"])
    cost = "X G" if plan["metric"]=="paid" else "G"
    cost = plan.get("printed") or cost
    lines = ["Name:Component Probe", "ManaCost:"+cost]
    if body:
        lines.extend(["Types:Creature Beast", "PT:4/4",
           "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Stage0 | TriggerDescription$ Probe"])
    else:
        lines.append("Types:Sorcery")
    for i, node in enumerate(plan["nodes"]):
        command = (f"SVar:Stage{i}:DB$ " if i or body else "A:SP$ ") + node
        if i+1 < len(plan["nodes"]):
            command += f" | SubAbility$ Stage{i+1}"
        lines.append(command)
    if plan["amount"]:
        lines.append("SVar:X:Count$"+plan["amount"])
    return dict(**plan, script="\n".join(lines+["Oracle:Probe"]), name="Component Probe",
                cost=cost, body=body, mode="isolated")


def raised_cost(extras):
    if len(extras)==1 and extras[0].startswith("S:Mode$ RaiseCost | "):
        obj = fields(extras[0][2:])
        price,desc = obj.pop("Cost",None),obj.pop("Description",None)
        if (obj == dict(Mode="RaiseCost",ValidCard="Card.Self",EffectZone="All",Type="Spell")
                and price in EXTRA and desc=="As an additional cost to cast this spell, "+EXTRA[price][1]+"."):
            return price


def original(decoded):
    try:
        return single_entry(decoded)
    except ValueError as old:
        try:
            return compose_cases.compile_program(decoded,sys.modules[__name__])
        except ValueError as why:
            raise ValueError(str(old)+" / "+str(why)) from why


def single_entry(decoded):
    lines, defs, nodes, roots, extras = decoded
    raised = raised_cost(extras)
    require(len(roots)==1 and (not extras or raised), "多异能或其他指令")
    require(len(lines)>=5 and lines[0].startswith("Name:") and lines[-1].startswith("Oracle:"),
            "牌面不全")
    name, cost = lines[0][5:], lines[1][9:]
    require(lines[1].startswith("ManaCost:") and COST.fullmatch(cost), "特殊费用")
    root, = roots
    body = lines[2].startswith("Types:Creature ")
    if body:
        require(re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]) and lines[root].startswith("T:"), "生物事件")
        t = fields(lines[root][2:])
        desc = t.pop("TriggerDescription", "")
        ref = t.pop("Execute", None)
        require(t==dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",ValidCard="Card.Self"),
                "触发上下文")
        plan, used, words = chain(ref,defs,nodes)
        words = [desc]+words
    else:
        require(re.fullmatch(r"Types:(Instant|Sorcery)( Arcane| Lesson)?",lines[2]) and lines[root].startswith("A:SP$ "),
                "尚未覆盖的入口")
        plan, used, words = chain(root,defs,nodes)
        require(not any(op["scope"]=="source" for op in plan["ops"]), "非永久物来源")
    if raised:
        require(not body and "payment" not in plan and not plan["metric"], "费用叠加")
        plan.update(payment=raised, printed="")
    require(len(lines)==5+int(body)+len(defs)+len(extras) and set(nodes)==used
            and set(defs)==({r for r in used if isinstance(r,str)} | ({"X"} if plan["metric"] else set())),
            "存在未验证定义")
    require((plan["metric"]=="paid")==("X" in cost), "X 费用不匹配")
    normalize = lambda s: " ".join(s.replace("CARDNAME",name).replace(r"\n"," ").split())
    if "payment" in plan:
        require(plan["printed"] in ("",cost), "额外费用与牌面不符")
        prefix = "As an additional cost to cast this spell, "+EXTRA[plan["payment"]][1]+"."
        require(lines[-1][7:].startswith(prefix), "费用说明不符")
        if words and not words[0].startswith(prefix):
            words.insert(0,prefix)
    oracle = lines[-1][7:]
    if any(o.get("token")=="c_a_treasure_sac" for o in plan["ops"]):
        for pronoun in ("It's an artifact","They're artifacts"):
            oracle = oracle.removesuffix(' ('+pronoun+' with "{T}, Sacrifice this token: Add one mana of any color.")')
    require(words and normalize(" ".join(words))==normalize(oracle), "说明或额外效果")
    return dict(**plan, name=name, cost=cost, body=body, mode="original")


DRIVERS = {
    "life":dict(Mode="LifeGained", ValidPlayer="You", TriggerZones="Battlefield"),
    "enter":dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",
                 ValidCard="Creature.Other+YouCtrl",TriggerZones="Battlefield"),
    "creature":dict(Mode="SpellCast",ValidCard="Creature",ValidActivatingPlayer="You",TriggerZones="Battlefield"),
    "noncreature":dict(Mode="SpellCast",ValidCard="Card.nonCreature",ValidActivatingPlayer="You",TriggerZones="Battlefield"),
}


def series(t, ref, defs, nodes, body):
    driver = next((k for k,v in DRIVERS.items() if v==t),None)
    require(driver,"未识别的触发入口")
    plan,_,_ = chain(ref,defs,nodes)
    require(not plan["metric"] and not plan["target"], "可变触发")
    delta = [0,0,0,0]
    for op in plan["ops"]:
        kind, scope = op["op"], op["scope"]
        require((kind in LIFE-{"Mill"} and scope in ("me","them")) or
                (kind=="PutCounter" and body and scope=="source"), "触发结果待建模")
        n = int(op["n"])
        if kind=="Draw":
            require(scope=="me","对手抓牌")
            delta[2] += n
        elif kind=="PutCounter":
            delta[3] += n
        else:
            delta[int(scope=="them")] += n if kind=="GainLife" else -n
    require(any(delta) and not(driver=="life" and delta[0]>0),"无变化或自循环")
    return dict(**plan,driver=driver,delta=delta)


def series_sample(plan):
    driver = plan["driver"]
    good = {"life":"Whitesun's Passage","enter":"Memnite",
            "creature":"Memnite","noncreature":"Bone Saw"}[driver]
    control = "Memnite" if good!="Memnite" else "Bone Saw"
    events = [good,control,good]
    fixture = dict(name="trigger sequence",players=[
        dict(life=50,hand=events,battlefield=[plan["name"]]+["Plains"]*4,library=["Island"]*32),
        dict(life=50,hand=[],battlefield=[],library=["Forest"]*32)],
        start=dict(turn=5,active=0,phase="main1"))
    # A caused counter trigger can follow the life trigger only once per turn.
    secondary = ("T:Mode$ CounterAddedOnce | ValidCard$ Card.Self | CounterType$ P1P1 | "
                 "TriggerZones$ Battlefield | ActivationLimit$ 1 | Execute$ TrigDraw | TriggerDescription$ ")
    script = plan["script"].splitlines()
    follow = (driver=="life" and plan["delta"][3]>0 and
              any(line.startswith(secondary) for line in script) and
              "SVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1" in script)
    twice = driver=="life" and any(line.startswith(
        "S:Mode$ Panharmonicon | ValidMode$ LifeGained | ValidCard$ Permanent.YouCtrl | ValidPlayer$ You | Description$ ")
        for line in script)
    require(not (twice and follow),"倍增与限次混合")
    states = []
    for i,hits in enumerate((1,1,2)):
        a,b,draw,counters = [hits*v*(2 if twice else 1) for v in plan["delta"]]
        draw += int(follow)
        states.append([50+a+5*hits*(driver=="life"),50+b,2-i+draw,32-draw,counters])
    return dict(fixture=fixture,steps=states,follow=follow,twice=twice)


def contexts(decoded):
    """Try the actual card even if a different ability on it is not modeled."""
    lines, defs, nodes, roots, extras = decoded
    if len(lines)<4 or not lines[2].startswith("Types:") or "ALTERNATE" in lines:
        return
    name, cost = lines[0][5:], lines[1][9:]
    types = lines[2][6:].split()
    body = "Creature" in types
    if body and not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
        return
    if "Aura" in types or "Planeswalker" in types or "Battle" in types:
        return
    for i in roots:
        raw = lines[i]
        act = raw.startswith("A:AB$ ")
        try:
            if act:
                price = fields(nodes[i]).get("Cost","")
                tap = "T" in price.split()
                mana = " ".join(v for v in price.split() if v!="T") or "0"
                require("X" not in price and COST.fullmatch(mana) and
                        (mana!="0" or tap) and "Cost$ " in raw, "启动费用")
                ref = i
            elif raw.startswith("T:") and (body or set(types)&{"Artifact","Enchantment"}):
                t = fields(raw[2:])
                ref = t.pop("Execute",None)
                t.pop("TriggerDescription",None)
                if t in DRIVERS.values():
                    yield dict(**series(t,ref,defs,nodes,body),name=name,mode="context",
                               body=body,cost=cost,line=i+1)
                    continue
                require(body and t==dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",
                                ValidCard="Card.Self"), "触发条件")
                mana, tap = cost, False
            elif raw.startswith("A:SP$ ") and set(types) & {"Instant","Sorcery"}:
                ref, mana, tap = i, cost, False
            else:
                continue
            require(COST.fullmatch(mana),"费用")
            plan, _, _ = chain(ref,defs,nodes)
            require(("X" in mana)==(plan["metric"]=="paid"),"不同费用")
            require(body or all(op["scope"]!="source" for op in plan["ops"]), "特殊来源")
            if act:
                # SA exposes mana actions on a separate list (ActivateMana).
                index=sum(line.startswith("A:AB$ ") and not line.startswith("A:AB$ Mana |")
                          for line in lines[:i])
                if index:
                    plan["actionIndex"]=index
            yield dict(**plan, name=name, mode="context", body=body, cost=mana,
                       activation=act, tap=tap, line=i+1)
        except ValueError:
            continue


def samples(plan):
    if "program" in plan:
        yield from compose_cases.samples(plan,sys.modules[__name__])
        return
    if "driver" in plan:
        yield series_sample(plan)
        return
    t = plan["target"]
    if t in FILTERS:
        for kind in FILTERS[t]:
            for side in ("mine","foe"):
                yield example(plan,side,0,kind)
        return
    targets = {"": ["none"], "player":["A","B"], "enemy":["B"], "any":["A","B","mine","foe"],
               "ally":["mine"], "foe":["foe"], "body":["mine","foe"]}[t]
    for target in targets:
        for count in ([0,1,3] if plan["metric"] else [0]):
            yield example(plan, target, count)
            if plan.get("payment")==EITHER:
                yield example(plan, target, count, alternate=True)


def example(plan, target, count, kind=None, alternate=False):
    """Compute expected changes from a small independent model, before starting SA."""
    metric, cost = plan["metric"], plan["cost"]
    lands = []
    for v in cost.split():
        if v=="X" or v.isdigit():
            lands.extend(["Plains"]*(count if v=="X" else int(v)))
        else:
            lands.append(dict(W="Plains",U="Island",B="Swamp",R="Mountain",G="Forest")[v])
    activate = plan.get("activation",False)
    mine = ["Gigantosaurus"] + lands
    foe = ["Gigantosaurus"]
    hand = [] if activate else [plan["name"]]
    yard = []
    if activate:
        mine.append(plan["name"])
    if metric in ("creatures","both","enemies"):
        mine.extend(["Runeclaw Bear"]*count)
        foe.extend(["Runeclaw Bear"]*(1 if metric!="enemies" else count))
    elif metric=="artifacts":
        mine.extend(["Bone Saw"]*count)
        foe.append("Bone Saw")
    elif metric=="lands":
        mine.extend(["Forest"]*count)
        foe.append("Forest")
    elif metric=="domain":
        mine.extend(["Island","Swamp","Mountain"][:count])
    elif metric in ("yard","dead","spells"):
        yard = ["Forest"] + ["Holy Day" if metric=="spells" else "Runeclaw Bear"]*count
    elif metric=="hand":
        hand.extend(["Island"]*count)
    types = plan["script"].splitlines()[2][6:].split()
    extra = {}
    if kind:
        title = OBJECTS[kind]
        # Separate the target from the mana base and any sacrifice fodder.
        if title=="Forest":
            title = "Island" if "Island" not in mine else "Forest"
        require(title=="Gigantosaurus" or title not in mine+foe,"同名目标")
        if title!="Gigantosaurus":
            (foe if target=="foe" else mine).append(title)
        bad = "Gigantosaurus" if "Creature" not in FILTERS[plan["target"]] else "Forest"
        if bad not in foe:
            foe.append(bad)
        extra["object"] = dict(title=title,invalid=bad,zone="Battlefield",tapped=False)
    if "payment" in plan:
        pay = plan["payment"]
        item = "Runeclaw Bear" if alternate else EXTRA[pay][0]
        require(item not in mine+hand, "费用与场景同名")
        (hand if pay.startswith("Discard") else mine).append(item)
        extra["paidCard"] = item
    fixture = dict(name="generated", players=[
        dict(life=50,hand=hand,battlefield=mine,graveyard=yard,library=["Island"]*48),
        dict(life=50,hand=[],battlefield=foe,graveyard=["Runeclaw Bear","Holy Day"],library=["Forest"]*48)],
        start=dict(turn=5,active=0,phase="main1"))
    body = plan["body"]
    state = [[50,len(hand)-int(not activate),48,len(yard),0],[50,0,48,2,0]]
    if "payment" in plan:
        state[0][3] += 1
        state[0][1] -= int(plan["payment"].startswith("Discard"))
    actors = {"mine":[10,10],"foe":[10,10]}
    if body:
        actors["source"] = list(map(int,plan["script"].splitlines()[3][3:].split("/")))
    pieces = {k:dict(pt=pt.copy(), counters=0, damage=0, tapped=k=="source" and plan.get("tap",False),
                     keys={}, zone="Battlefield") for k,pt in actors.items()}
    permanent = body or activate
    def x():
        # Recompute on each link. Draw followed by hand-size life gain must
        # include the newly drawn cards. The resolving spell is not in the yard.
        n = {"":0,"paid":count,"artifacts":count+int(permanent and "Artifact" in types),
             "lands":len(lands)+count,"domain":len(set(mine)&{"Plains","Island","Swamp","Mountain","Forest"}),
             "hand":state[0][1],"yard":state[0][3],"dead":count,"spells":count,
             "creatures":1+count+int(body),"both":3+count+int(body),"enemies":1+count}[metric]
        op = plan["amount"].partition("/")[2]
        return {"":n,"Times.2":2*n,"Times.3":3*n,"Plus.1":n+1,"Plus.2":n+2}[op]
    for op in plan["ops"]:
        kind, scope = op["op"],op["scope"]
        def value(k):
            v = op.get(k,"0")
            return (-1 if v.startswith("-") else 1)*x() if v.endswith("X") else int(v)
        n = value("n")
        key = {"me":"A","them":"B","source":"source","controller":"B" if target=="foe" else "A"}.get(scope,target)
        idx = int(key in ("B","foe"))
        player = state[idx]
        if kind=="Token":
            extra["created"] = dict(key=op["token"],n=n,seat=idx,tapped=op["tapped"])
            continue
        if "object" in extra and scope in FILTERS:
            obj = extra["object"]
            if kind=="Tap":
                obj["tapped"]=True
            else:
                obj["zone"]=op.get("dest","Graveyard")
                state[idx][{"Hand":1,"Graveyard":3,"Exile":4}[obj["zone"]]] += 1
            if obj["title"]=="Gigantosaurus":
                pieces[key].update(zone=obj["zone"],tapped=obj["tapped"])
            continue
        if kind in LIFE and key in ("A","B"):
            if kind in ("Draw","Mill"):
                player[2] -= n
                player[1 if kind=="Draw" else 3] += n
            else:
                player[0] += n if kind=="GainLife" else -n
            continue
        affected = {"all":list(pieces),"myTeam":[k for k in pieces if k!="foe"],
                    "theirTeam":["foe"]}.get(scope,[key])
        for k in affected:
            obj = pieces[k]
            if obj["zone"]!="Battlefield":
                require(kind=="PumpAll","重复访问已离场目标")
                continue
            if kind in ("Pump","PumpAll"):
                obj["pt"][0] += value("p")
                obj["pt"][1] += value("t")
                for keyword in op["keys"]:
                    obj["keys"][keyword] = True
            elif kind=="PutCounter":
                obj["counters"] += n
                obj["pt"] = [a+n for a in obj["pt"]]
            elif kind=="Tap":
                obj["tapped"] = True
            elif kind=="DealDamage":
                obj["damage"] += n
            elif kind in ("Destroy","ChangeZone"):
                obj["zone"] = op.get("dest","Graveyard")
                state[int(k=="foe")][{"Hand":1,"Graveyard":3,"Exile":4}[obj["zone"]]] += 1
            else:
                raise ValueError("未检查的效果")
    for k,obj in pieces.items():
        if obj["zone"]=="Battlefield" and obj["pt"][1]<=obj["damage"]:
            obj["zone"]="Graveyard"
            state[int(k=="foe")][3]+=1
        obj["end"] = [v+obj["counters"] for v in actors[k]]
    if not permanent:
        state[0][3]+=1
    return dict(**extra,fixture=fixture,target=target,players=state,pieces=pieces,
                x=count if metric=="paid" else 0, expiry=any(a["op"] in ("Pump","PumpAll") for a in plan["ops"]))

def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",",":")).encode()



def context_samples(plan, base):
    """Model interactions only on the actual source. Never infer the unexplored branches."""
    from copy import deepcopy
    lines = plan["script"].splitlines()
    activated = plan.get("activation")
    text = set(lines)
    triggers = set()
    for line in lines:
        if line.startswith("T:") and " | TriggerDescription$ " in line:
            triggers.add(line.partition(" | TriggerDescription$ ")[0])
    # Set up an equal amount of mana without the enabling land subtype.
    present = re.search(
        r"^S:Mode\$ Continuous \| Affected\$ Card.Self \| AddPower\$ 1 \| AddToughness\$ 1"
        r" \| IsPresent\$ (Forest|Swamp|Mountain|Island|Plains)\.YouCtrl \| Description\$ ",
        plan["script"], re.M)
    op = plan["ops"][0]
    for sample in base:
        mine = sample["fixture"]["players"][0]
        pieces = sample["pieces"]
        me = sample["players"][0]
        src = pieces.get("source")
        goal = sample["target"]
        def adjust(piece, power, toughness):
            for attr in ("pt","end"):
                piece[attr][0] += power
                piece[attr][1] += toughness
        if activated and src and present and not plan["metric"]:
            land = present[1]
            field = mine["battlefield"]
            if land in field:
                alternate = deepcopy(sample)
                gate = {"Island":"Azorius Guildgate", "Plains":"Azorius Guildgate",
                        "Swamp":"Dimir Guildgate","Forest":"Gruul Guildgate","Mountain":"Gruul Guildgate"}[land]
                alternate["fixture"]["players"][0]["battlefield"] = [gate if n==land else n for n in field]
                yield alternate
            else:
                yield deepcopy(sample)
                field.append(land)
            adjust(src, 1, 1)
        if activated and any(v.startswith("S:Mode$ Continuous | Affected$ Creature | AddPower$ -1 | Description$ ") for v in lines):
            for piece in pieces.values():
                adjust(piece,-1,0)
        if (not activated and src and "SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True" in text
                and any(v.startswith("R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplacementResult$ Updated | ReplaceWith$ ETBTapped | Description$ ") for v in lines)):
            src["tapped"] = True
        if activated and src:
            counter = "SVar:TrigCounter:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1"
            gain = "T:Mode$ LifeGained | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ TrigCounter"
            hit = "T:Mode$ DamageDoneOnce | ValidTarget$ Creature.OppCtrl | TriggerZones$ Battlefield | Execute$ TrigCounter"
            if counter in text and ((gain in triggers and me[0]>50) or (hit in triggers and pieces["foe"]["damage"]>0)):
                adjust(src,1,1)
                src["counters"] += 1
            if (goal=="mine" and pieces["mine"]["counters"]>0
                    and "SVar:X:Count$Valid Creature.Other+YouCtrl+counters_GE1_P1P1" in text
                    and any(s.startswith("S:Mode$ Continuous | Affected$ Card.Self | AddPower$ X | AddToughness$ X | Description$ ") for s in lines)):
                adjust(src,1,1)
            if (op==dict(op="Mill",scope="me",n="1")
                    and "T:Mode$ ChangesZone | Origin$ Any | Destination$ Graveyard | ValidCard$ Land.YouOwn | TriggerZones$ Battlefield | Execute$ TrigGain" in triggers
                    and "SVar:TrigGain:DB$ GainLife | Defined$ You | LifeAmount$ 1" in text):
                alternate = deepcopy(sample)
                alternate["fixture"]["players"][0]["library"] = ["Holy Day"]*48
                yield alternate
                me[0] += 1
        if (not activated and src and plan["ops"]==[dict(op="Draw",scope="me",n="1")]
                and "SVar:HandCount:PlayerCountPropertyYou$CardsInHand" in text
                and "SVar:DBDrawMore:DB$ Draw | Defined$ You | NumCards$ 2" in text
                and any(s.startswith("R:Event$ Draw | ValidPlayer$ You | CheckSVar$ HandCount | SVarCompare$ LE1 | ReplaceWith$ DBDrawMore | Description$ ") for s in lines)):
            for hand_size in (0,1,2):
                alternate = deepcopy(sample)
                alternate["fixture"]["players"][0]["hand"].extend(["Forest"]*hand_size)
                player = alternate["players"][0]
                player[1] += hand_size + int(hand_size<=1)
                player[2] -= int(hand_size<=1)
                yield alternate
            continue
        yield sample

def compile_all(cards, scripts, *, context_model=None):
    cases, rows = {}, {}
    shared = {}
    def add(plan):
        ident = encode(plan)
        if ident in shared:
            return shared[ident]
        samples_ = list(samples(plan))
        if plan["mode"] == "context" and "driver" not in plan and "program" not in plan:
            samples_ = list(context_samples(plan, samples_))
            if context_model:
                context_model(plan,samples_)
        data = dict(plan=plan, samples=samples_)
        key = sha(encode(data))
        cases.setdefault(key, dict(id=key, **data))
        shared[ident] = key
        return key

    for card in cards:
        if card["status"]=="active":
            continue
        name = card["name"]
        require(name not in rows, "同名候选")
        row = rows[name] = dict(name=name, zh=card["zh"], fingerprint=card["script_sha256"],
                                links=[], real=[], complete="", blockers=[])
        if card["status"]!="candidate":
            row["blockers"].append("印刷或脚本映射")
            continue
        script = scripts[name]
        require(sha(script.encode())==row["fingerprint"] and script.splitlines()[0]=="Name:"+name,
                "脚本身份变化 "+name)
        try:
            decoded = decode(script)
        except ValueError as exc:
            row["blockers"].append(str(exc))
            continue
        lines, defs, nodes, roots, extras = decoded
        try:
            plan = original(decoded)
            row["complete"] = add(dict(**plan,script=script))
        except ValueError as exc:
            row["blockers"].append(str(exc))
            paths=list(contexts(decoded))
            for plan in paths + list(compose_cases.activation_pairs(paths)):
                try:
                    row["real"].append(add(dict(**plan,script=script)))
                except ValueError as why:
                    row["blockers"].append(str(why))
        for ref, raw in nodes.items():
            # Index complete chains AND their leaves so a new component can
            # invalidate dependent combinations without approving the parent.
            for single in ([False,True] if "SubAbility$ " in raw else [False]):
                try:
                    plan, _, _ = chain(ref,defs,nodes,single)
                    key = add(isolate(plan))
                    row["links"].append(dict(ref=ref, part="leaf" if single else "chain", id=key))
                except ValueError as why:
                    row["blockers"].append(str(why))
    return rows, cases


def execute(runner, folder, cases, signature, previous=None):
    """Cache only successful results of byte-identical scenarios on the same runner."""
    cache = folder/"results.json"
    results = {}
    # The current run (including a failure) supersedes any earlier witness.
    for path in (previous, cache):
        if not path or not path.is_file():
            continue
        prior = json.loads(path.read_bytes())
        if prior.get("signature") != signature:
            continue
        for key, r in prior["records"].items():
            results.pop(key, None)
            if (key in cases and r["id"]==key and r["error"] is None
                    and r["done"]==len(cases[key]["samples"])>0):
                results[key] = r
    pending = [c for k,c in cases.items() if k not in results]
    print(len(cases),"plans,",len(pending),"to run",flush=True)
    if pending:
        path = folder/"run.jsonl"
        path.write_bytes(b"".join(encode(c)+b"\n" for c in pending))
        proc = subprocess.run([runner,path],capture_output=True,check=True,timeout=300)
        lines = proc.stdout.splitlines()
        require(len(lines)==len(pending),"引擎输出不完整")
        for c,line in zip(pending,lines):
            r = json.loads(line)
            require(c["id"]==r["id"] and (r["error"] or r["done"]==len(c["samples"])>0),
                    "引擎用例不完整")
            results[r["id"]] = r
    require(results.keys()==cases.keys(),"验证集不完整")
    temp = cache.with_suffix(".tmp")
    temp.write_bytes(encode(dict(signature=signature,records=results)))
    temp.replace(cache)
    return results


def coverage_rows(cases, results):
    """One line per executable path, even when it spans several mechanisms."""
    for key,case in sorted(cases.items()):
        p, r = case["plan"], results[key]
        tags = []
        scope = p["program"][0]["target"] if "program" in p else p["target"]
        if scope in FILTERS:
            tags.append("特殊目标")
        if any(op["op"]=="Token" for op in p["ops"]):
            tags.append("衍生物")
        if "driver" in p:
            tags.append("连续触发")
        if "payment" in p:
            tags.append("额外费用")
        if not tags:
            continue
        yield dict(检查项="、".join(tags),层级={"isolated":"独立组件","context":"原牌局部",
                   "original":"整牌引擎"}[p["mode"]],牌名=p["name"] if p["mode"]!="isolated" else "",
                   效果=" → ".join(op["op"] for op in p["ops"]),目标=scope,
                   模板="、".join(op["token"] for op in p["ops"] if op["op"]=="Token"),
                   事件=p.get("driver",""),费用=p.get("payment",""),
                   场景数=len(case["samples"]),完成数=r["done"],
                   检查="通过" if r["error"] is None else "需复核",用例=key)


def report(folder, rows, cases, results):
    ok = {k for k,r in results.items() if r["error"] is None}
    counts = Counter()
    reasons = Counter()
    cards, issues, proposed = [], [], {}
    for name,row in rows.items():
        complete = row["complete"]
        real = set(row["real"])
        parts = {link["id"] for link in row["links"]}
        linked = parts | real | ({complete} if complete else set())
        failed = linked - ok
        if complete in ok and not failed:
            state = "原牌整链通过待双端"
            proposed[name] = dict(script=row["fingerprint"],test=complete)
        elif complete:
            state = "原牌整链需复核"
        elif real & ok:
            state = "原牌部分路径通过"
        elif parts & ok:
            state = "仅独立组件通过"
        elif failed:
            state = "未通过需复核"
        else:
            state = "无可执行路径" if "印刷或脚本映射" not in row["blockers"] else "映射待核查"
        counts[state]+=1
        reasons.update(set(row["blockers"]))
        cards.append(dict(中文名=row["zh"],英文名=name,核验=state,原牌整链=complete,
                          原牌局部通过=len(real & ok),组件通过=len(parts & ok),需复核=len(failed),
                          待处理=" / ".join(dict.fromkeys(row["blockers"])),脚本指纹=row["fingerprint"],
                          用例="; ".join(sorted(linked)),引擎="Forge"))
        for key in sorted(failed):
            r = results[key]
            plan = cases[key]["plan"]
            issues.append(dict(英文名=name,环境=plan["mode"],效果=" → ".join(o["op"] for o in plan["ops"]),
                               完成场景数=r["done"],首个异常=r["error"][:320],用例=key))
    write_rows(folder/"全库分流.csv", cards)
    extensions=list(coverage_rows(cases,results))
    if extensions:
        write_rows(folder/"扩展验证.csv",extensions)
    if issues:
        write_rows(folder/"需复核.csv",issues)
    else:
        (folder/"需复核.csv").write_text("英文名,环境,效果,完成场景数,首个异常,用例\n",encoding="utf-8-sig")
    (folder/"queue.json").write_bytes(encode(proposed))
    (folder/"dependencies.json").write_bytes(encode(rows))
    (folder/"cases.jsonl").write_bytes(b"".join(encode(c)+b"\n" for c in cases.values()))
    print(counts)
    print("top boundaries",reasons.most_common(6))
    print("passing",Counter(cases[k]["plan"]["mode"] for k in ok))
    print("failed",Counter(cases[k]["plan"]["mode"] for k in cases.keys()-ok))



def snapshot(data):
    # Only complete source paths can be exported to the reviewed scenario set.
    plan = data["plan"]
    require(plan["mode"]=="original" and data["samples"], "独立组件不能进入整牌清单")
    return dict(plan={k:v for k,v in plan.items() if k!="script"}, samples=data["samples"])


def reviewed(script, entry):
    plan = original(decode(script))
    plan["script"] = script
    data = dict(plan=plan, samples=list(samples(plan)))
    ident = sha(encode(data))
    require(entry == snapshot(data), "验证场景已经变化 "+plan["name"])
    return ["components:"+ident]


def export(folder, rows, cases, results, path):
    # Never overwrite a reviewed cohort. Re-derive each script at profile time.
    batch = {}
    for name, row in rows.items():
        test = row["complete"]
        if not test or any(results[key]["error"] is not None for key in
                           [test] + [v["id"] for v in row["links"]]):
            continue
        data = cases[test]
        entry = snapshot(data)
        paths = reviewed(data["plan"]["script"], entry)
        require(paths == ["components:"+test], "脚本与场景不一致")
        batch[name] = [row["fingerprint"],paths,entry]
    require(batch,"没有可复核的原牌")
    dest = folder/path
    with dest.open("xb") as stream:
        stream.write(encode(batch)+b"\n")



def reconcile(number, folder, rows, cases, results):
    """Separate local admissions from partial evidence using existing dual-platform receipts."""
    from review_queue import verify_passed
    from review_groups import read_rows
    from auto_family import APPROVED
    current, previous = BASE/f"batch{number+1}", BASE/f"batch{number}"
    def load(p):
        return json.loads(p.read_bytes())
    trial = load(current/"trial.json")
    baseline = load(previous/"trial.json")
    require(trial==load(APPROVED) and baseline["cards"].items() <= trial["cards"].items(),
            "审批清单或基线不一致")
    delta = trial["cards"].keys()-baseline["cards"].keys()
    queue = load(folder/"queue.json")
    require(delta and delta <= queue.keys(), "新增牌超出整链验证范围")
    for sub, dest, exe in [("worker",Path("Assets/StreamingAssets/SaRuntime"),"mtgb-sa.exe"),
                           ("linux",BASE.parent/"sa-server-linux","mtgb-sa")]:
        staged = BASE.parent/"sa-check-current"/f"{sub}{number+1}"
        for file in (exe,"printings.tsv"):
            require(sha((dest/file).read_bytes())==sha((staged/file).read_bytes()),"运行库与候选不一致")
    cards = read_rows(folder/"全库分流.csv")
    old = {c["name"]:c for c in map(json.loads,(previous/"cards.jsonl").read_bytes().splitlines())
           if c["name"] in delta}
    admitted = []
    for row in cards:
        n = row["英文名"]
        row.update(候选印刷标识="",专项验证="",待验证项=row["待处理"],后续处理=row["核验"],
                   受检帧数="",效果用例="",新增印刷数=0,核验路径="")
        if n in delta:
            key = rows[n]["complete"]
            require(results[key]["error"] is None and
                    trial["checks"][n]["paths"]==["components:"+key] and
                    reviewed(cases[key]["plan"]["script"],snapshot(cases[key]))==["components:"+key],
                    "与受检场景不一致 "+n)
            row["候选印刷标识"]="; ".join(sorted(old[n]["prints"]))
            row["核验"]="整链、引擎及双端通过"
            admitted.append(row)
    proofs = verify_passed(BASE,number+1,admitted,trial)
    require(len(admitted)==len(delta) and len(cards)==len(rows),"遗漏候选")
    write_rows(current/f"第{number+1}批逐牌核验.csv",admitted)
    write_rows(current/f"第{number+1}批全库分流.csv",cards)
    print("admitted",len(admitted),"printings",len(proofs))


def priorities(folder, rows, cases):
    # One vote per parent script, never per printing or per reference to a node.
    users = defaultdict(set)
    unmet = Counter()
    for name, row in rows.items():
        for link in row["links"]:
            users[link["id"]].add(name)
        if row["complete"]:
            continue
        unmet.update(set(row["blockers"]))
    if users:
        write_rows(folder/"组件复用.csv",[
            dict(涉及牌名数=len(names),效果链=" → ".join(cases[key]["plan"]["nodes"]),
                 计数来源=cases[key]["plan"]["amount"],场景数=len(cases[key]["samples"]),用例=key)
            for key,names in sorted(users.items(),key=lambda item:(-len(item[1]),item[0]))])
    if unmet:
        write_rows(folder/"待补条件.csv",[dict(待处理项=k,涉及牌名数=count) for k,count in unmet.most_common()])


def run(number, source, runner, stage=False, verify=False):
    batch = BASE/f"batch{number}"
    folder = BASE/f"wave{number+1}"/"component-lab"
    folder.mkdir(exist_ok=True,parents=True)
    inv = (batch/"cards.jsonl").read_bytes()
    inventory = json.loads((batch/"plan.json").read_bytes())
    require(inventory["inventory_sha256"]==sha(inv) and inventory["tests_run"], "旧清单校验失败")
    if source.is_dir():
        from catalog import load_sources
        rev, grouped, *_ = load_sources(str(source.resolve()))
        require(rev==inventory["engine"], "引擎版本不一致")
        scripts = {n:v[0] for n,v in grouped.items() if len(v)==1}
    else:
        scripts = json.loads(source.read_bytes())
    rows, cases = compile_all(map(json.loads,inv.splitlines()), scripts)
    require(len(rows)==sum(n for state,n in inventory["status"].items() if state!="active"),"遗漏原始条目")
    def signature():
        return dict(engine=inventory["engine"], runner=sha(runner.read_bytes()),
                    harness=sha((HERE/"tests/support/component_lab.rs").read_bytes()))
    before = signature()
    older = BASE/f"wave{number}"/"component-lab"/"results.json"
    results = execute(runner,folder,cases,before,older)
    compose_cases.verify_controls(folder,runner,cases,results,encode)
    require(signature()==before,"引擎文件已替换")
    report(folder,rows,cases,results)
    priorities(folder,rows,cases)
    compose_cases.diagnose(folder,rows,cases,results,scripts,write_rows)
    if verify:
        reconcile(number,folder,rows,cases,results)
    if stage:
        export(folder,rows,cases,results,"staged.json")


if __name__=="__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline",type=int)
    cli.add_argument("scripts",type=Path,help="Pinned SA checkout or a name-to-script JSON snapshot")
    cli.add_argument("runner",type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument("--stage",action="store_true")
    mode.add_argument("--reconcile",action="store_true")
    args = cli.parse_args()
    run(args.baseline,args.scripts,args.runner.resolve(),args.stage,args.reconcile)
