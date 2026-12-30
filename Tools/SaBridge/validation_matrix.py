"""Read-only cross-card SA regression matrix. No enrollment or publication path."""
import argparse
import io
import tarfile
from collections import Counter
from copy import deepcopy
from itertools import combinations, product
import json
from pathlib import Path
import re
import subprocess
import os
from tempfile import TemporaryDirectory

import component_lab as lab
from component_lab import encode, sha, require
from quantity_plan import fields
from review_groups import write_rows
from matrix_model import fixture, resolve, targets, KEYS, WALKER, has_walker

NUM = dict(DealDamage="NumDmg",Draw="NumCards",Mill="NumCards",LoseLife="LifeAmount",
           GainLife="LifeAmount",PutCounter="CounterNum")


def parse_step(raw,x):
    d=fields(raw)
    op=d.pop("SP",None) or d.pop("DB",None)
    after=d.pop("SubAbility",None)
    for k in ("SpellDescription","TgtPrompt"):
        d.pop(k,None)
    common={"ValidTgts","TargetMin","TargetMax","Defined"}
    result=dict(op=op)
    if "Cost" in d:
        result["price"]=d.pop("Cost")
    def value(key):
        v=d.pop(key)
        require(re.fullmatch(r"[+-]?(\d+|X)",v),"variable "+v)
        return v if x is None and v.endswith("X") else int(v.replace("X",str(x)))
    if op in NUM:
        require(NUM[op] in d, "implicit number")
        result["n"]=value(NUM[op])
        require(result["n"]=="X" or 0<=result["n"]<=12,"amount")
        if op=="PutCounter":
            require(d.pop("CounterType",None)=="P1P1","counter type")
    elif op=="Token":
        common={"TokenScript","TokenOwner","TokenTapped"}
        require("TokenScript" in d and d.get("TokenTapped","False") in ("True","False"),"token settings")
        result["n"]=value("TokenAmount") if "TokenAmount" in d else 1
    elif op in ("Pump","PumpAll"):
        result.update(p=value("NumAtt") if "NumAtt" in d else 0,t=value("NumDef") if "NumDef" in d else 0,
                      keys=d.pop("KW").split(" & ") if "KW" in d else [])
        require(set(result["keys"])<=KEYS-{"Haste"},"keyword condition")
        if op=="PumpAll":
            require(d.get("ValidCards") in ("Creature","Creature.YouCtrl","Creature.OppCtrl","Creature.withFlying",
                    "Creature.YouCtrl+withFlying","Creature.YouCtrl+untapped","Creature.tapped"),"group selector")
            common={"ValidCards"}
    elif op=="ChangeZone":
        common|={"Origin","Destination","TgtZone","Tapped","GainControl"}
        require("Destination" in d and d.get("Origin") in ("Battlefield","Graveyard"),"zone route")
        require(d.get("TgtZone",d["Origin"])==d["Origin"],"different target zone")
        require(all(d.get(k,"False") in ("True","False") for k in ("GainControl","Tapped")),"zone flag")
    elif op not in ("Destroy","Tap","Untap"):
        raise ValueError("effect "+str(op))
    require(not d.keys()-common,"unhandled "+",".join(sorted(d.keys()-common)))
    require(not ("ValidTgts" in d and "Defined" in d),"overlapping selectors")
    require("ValidTgts" in d or not {"TargetMin","TargetMax"}&d.keys(),"target count without selector")
    result.update(d)
    return result,after


def branches(root,defs):
    raw=fields(root)
    if raw.get("SP")!="Charm":
        yield (),[root],[]
        return
    require(set(raw)<={"SP","Choices","CharmNum","MinCharmNum","SpellDescription"},"special mode rule")
    refs=raw.get("Choices","").split(",")
    hi=int(raw.get("CharmNum","1"))
    lo=int(raw.get("MinCharmNum",str(hi)))
    require(1<=lo<=hi<=min(4,len(refs)) and len(refs)<=6,"mode bounds")
    require(len(refs)==len(set(refs)) and all(k in defs for k in refs),"missing mode")
    for size in range(lo,hi+1):
        for modes in combinations(range(len(refs)),size):
            wrong=[["modes",[]]]
            if hi<len(refs):
                wrong.append(["modes",list(range(hi+1))])
            if size>1:
                wrong.append(["modes",[modes[0]]*size])
            yield modes,[defs[refs[i]] for i in modes],wrong


def chain(roots,defs,x):
    steps=[]
    for raw in roots:
        seen=set()
        while raw:
            require(raw not in seen and len(seen)<24,"cycle")
            seen.add(raw)
            step,ref=parse_step(raw,x)
            steps.append(step)
            if not ref:
                break
            require(ref in defs,"missing continuation")
            raw=defs[ref]
    return steps


def payments(prices,cost):
    if not prices:
        return [None]
    raw=prices[0].removeprefix(cost+" ")
    if raw in ("Discard<1/Card>","Discard<1/Land>"):
        return [(0,"hand","Forest")]
    by_type={"Creature":["Vampire Noble","Gigantosaurus"],"Artifact":["Bone Saw","Ornithopter"],
             "Artifact;Creature":["Vampire Noble","Bone Saw","Ornithopter"],
             "Creature;Enchantment":["Vampire Noble","Fervor"],"Artifact,Creature":["Vampire Noble","Ornithopter","Bone Saw"],
             "Permanent":["Bone Saw","Vampire Noble","Fervor"]}
    m=re.fullmatch(r"Sac<1/([A-Za-z;,]+)(?:/(?:artifact or creature|creature or enchantment|a creature|creature|artifact|permanent))?>",raw)
    require(m and m[1] in by_type,"cost "+raw)
    return [(0,"battlefield",title) for title in by_type[m[1]]]


def static_case(name,lines):
    """Check in-play modifiers, late entrants, and removing the source."""
    from matrix_model import UNITS, initial, stable, matches, buff, stats
    require(name not in UNITS,"fixture is source")
    cost=lines[1].removeprefix("ManaCost:")
    require(lab.COST.fullmatch(cost) and "X" not in cost,"static special mana")
    types=lines[2][6:].split()
    body="Creature" in types
    require(body or lines[2] in ("Types:Enchantment","Types:Artifact"),"static permanent")
    if body:
        require(re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]),"static variable body")
    abilities=lines[3+int(body):-1]
    require(lines[-1].startswith("Oracle:") and any(l.startswith("S:") for l in abilities)
            and all(l.startswith(("K:","S:")) for l in abilities),"other static abilities")
    keywords=[l[2:] for l in abilities if l.startswith("K:")]
    require(set(keywords)<=KEYS-{"Haste"},"static keyword")
    effects=[]
    for line in abilities:
        if not line.startswith("S:"):
            continue
        d=fields(line[2:])
        d.pop("Description",None)
        require(d.pop("Mode",None)=="Continuous" and "Affected" in d,"different static")
        selector=d.pop("Affected")
        require(re.fullmatch(r"Creature(?:\.(?:Other\+)?(?:YouCtrl|OppCtrl)(?:\+Other|\+withFlying)?|\.withFlying)?",selector),"static selector")
        p=int(d.pop("AddPower","0"))
        t=int(d.pop("AddToughness","0"))
        keys=d.pop("AddKeyword","").split(" & ") if "AddKeyword" in d else []
        require(not d and p>=0 and t>=0 and (p or t or keys) and set(keys)<=KEYS-{"Haste"},"static dependency")
        effects.append((selector,p,t,keys))
    s=fixture(name,cost,0,False,True)
    s["remove"]="Unsummon" if body else "Disenchant"
    s["mana"].extend(["Plains","Plains","Island"])
    s["fixture"]["players"][0]["battlefield"].extend(["Plains","Plains","Island"])
    state=initial(s)
    pt=list(map(int,lines[3][3:].split("/"))) if body else [None,None]
    state[0]["board"][name]=pt+[0,False,0,keywords]
    def modified():
        view=deepcopy(state)
        for selector,p,t,keys in effects:
            affected=0
            for i,player in enumerate(view):
                for n,row in player["board"].items():
                    if n==name:
                        applies=body and "Other" not in selector and "OppCtrl" not in selector and (
                            "withFlying" not in selector or "Flying" in row[5])
                    else:
                        applies=matches(selector.replace("Other+","").replace("+Other",""),(i,"battlefield",n))
                    if applies:
                        buff(row,p,t,keys)
                        affected+=1
            require(affected,"empty static branch")
        return stable(view)
    result=dict(reject=[True],stack=[1,1],resolved=modified())
    state[0]["board"]["Memnite"]=stats("Memnite")
    result["late"]=modified()
    del state[0]["board"][name]
    state[0]["hand" if body else "graveyard"].append(name)
    state[0]["graveyard"].append(s["remove"])
    result["removed"]=stable(state)
    return s,result


def enter(name,lines,defs,roots,extras):
    """The creature spell itself has no targets. Choose them when its trigger fires."""
    from matrix_model import UNITS
    require(name not in UNITS and len(roots)==1 and "Creature" in lines[2][6:].split(),"entry source")
    require(all(l.startswith("K:") and l[2:] in KEYS-{"Haste"} for l in extras),"entry modifiers")
    require(re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]),"entry body")
    cost=lines[1][9:]
    require(lab.COST.fullmatch(cost) and "X" not in cost,"entry mana")
    event=fields(lines[roots[0]][2:])
    ref=event.pop("Execute",None)
    event.pop("TriggerDescription",None)
    require(event==dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",ValidCard="Card.Self")
            and ref in defs,"entry predicate")
    steps=chain([defs[ref]],defs,None)
    require(not any("price" in d or d["op"]=="PumpAll" or any(str(d.get(k,"")).endswith("X")
                for k in ("n","p","t")) for d in steps),"entry variable or group")
    def can_be_only_target(d):
        # A newly arrived creature can itself be a second legal permanent.
        if d.get("Origin")=="Graveyard":
            return True
        arms=d["ValidTgts"].split(",")
        return all(a in ("Opponent","Player.Opponent") or "OppCtrl" in a or
                   a.split(".")[0] not in lines[2][6:].split()+["Permanent","Card","Any"]
                   for a in arms)
    goals=[targets(d,trigger=can_be_only_target(d)) for d in steps if "ValidTgts" in d]
    require(len(goals)<=1 and all(len(v)==1 for g,_ in goals for v in g),"entry target count")
    for picks in product(*(g[0] for g in goals)):
        s=fixture(name,cost,0,bool(goals),False)
        if any(map(has_walker,steps)):
            for seat in s["fixture"]["players"]:
                seat["battlefield"].append(WALKER)
        s["body"]=list(map(int,lines[3][3:].split("/")))+[0,False,0,[l[2:] for l in extras]]
        s["targets"]=picks
        s["automatic"]=bool(goals and not goals[0][1])
        s["reject"]=[["group",i,v] for i,(_,bad) in enumerate(goals) for v in bad]
        yield "entry"," → ".join(d["op"] for d in steps),(s,resolve(s,steps,name))


def proposals(name,script):
    lines,defs,_,roots,extras=lab.decode(script)
    if any(l.startswith("T:") for l in lines) and lines[2].split()[0] not in ("Types:Instant","Types:Sorcery"):
        if len(roots)==1 and lines[roots[0]].startswith("T:Mode$ ChangesZone ") and "ValidCard$ Card.Self " in lines[roots[0]]:
            yield from enter(name,lines,defs,roots,extras)
            return
        from matrix_events import stream
        yield from stream(name,lines,defs,chain)
        return
    if lines[2].split()[0] not in ("Types:Instant","Types:Sorcery"):
        yield "continuous","enter → late → leave",static_case(name,lines)
        return
    alternatives=[None]
    if len(extras)==1 and extras[0].startswith("K:AlternateAdditionalCost:"):
        alternatives=extras[0].split(":")[2:]
        require(len(alternatives)>1 and all(alternatives),"empty payment branch")
        extras=[]
    raised=lab.raised_cost(extras)
    require(len(roots)==1 and lines[roots[0]].startswith("A:SP$ ") and (not extras or raised),"multiple source directives")
    cost=lines[1].removeprefix("ManaCost:")
    require(lab.COST.fullmatch(cost),"special mana")
    if "X" in cost:
        require(defs.get("X")=="Count$xPaid","variable payment")
    expr=defs.get("X") if "X" not in cost else None
    root=lines[roots[0]][2:]
    for modes,paths,invalid in branches(root,defs):
        for (index,additional),x in product(enumerate(alternatives),[0,1,3] if "X" in cost else [0]):
            route=",".join(map(str,modes)) or "spell"
            label=route+" X="+str(x)+(f" payment={index}" if additional else "")
            try:
                steps=chain(paths,defs,None if expr else x)
                prices=[d["price"] for d in steps if "price" in d]+([raised] if raised else [])
                require(len(prices)<=1 and (not prices or "price" in steps[0] or raised),"nested price")
                more=life=0
                if additional:
                    require(not prices,"overlapping prices")
                    if match:=re.fullmatch(r"PayLife<(\d+)>",additional):
                        life=int(match[1])
                        require(0<life<50,"payment life")
                    elif additional.isdigit():
                        more=int(additional)
                        require(0<more<=12,"additional mana")
                    else:
                        prices=[additional]
                if expr:
                    require(any(str(d.get(k,"")).endswith("X") for d in steps for k in ("p","t","n")),"unused X")
                if len(paths)>1:
                    require(not any(d.get("Defined") in ("Targeted","TargetedController") for d in steps),
                            "mode-dependent references")
                goals=[targets(d) for d in steps if "ValidTgts" in d]
                grave=bool(goals) or bool(expr)
                late=any(d["op"]=="PumpAll" for d in steps)
                shape=" → ".join(d["op"] for d in steps)
                size=1
                for groups,_ in goals:
                    size*=len(groups)
                require(size<=96,"large target product")
                for picks,price in product(product(*(g[0] for g in goals)),payments(prices,cost)):
                    s=fixture(name,cost,x,grave,late)
                    if any(map(has_walker,steps)):
                        for seat in s["fixture"]["players"]:
                            seat["battlefield"].append(WALKER)
                    if life:
                        s["payLife"]=life
                    s["modes"]=modes
                    if additional:
                        s["additional"]=index
                        s["mana"].extend(["Plains"]*more)
                        s["fixture"]["players"][0]["battlefield"].extend(["Plains"]*more)
                    if price:
                        s["price"]=price
                        if price[1]=="hand":
                            s["fixture"]["players"][0]["hand"].append(price[2])
                        if price[1]=="battlefield" and any(price in group for group in picks):
                            yield label,"payment overlaps target",None
                            continue
                    if expr:
                        s["expr"]=expr
                    s["targets"]=picks
                    s["reject"]=invalid+[["group",i,v] for i,(_,bad) in enumerate(goals) for v in bad]
                    expect=resolve(s,steps,name)
                    yield label,shape,(s,expect)
            except (ValueError,KeyError) as err:
                yield label,str(err),None


def difference(a,b,p=""):
    if type(a)!=type(b):
        return p+" type mismatch"
    if isinstance(a,dict):
        if a.keys()!=b.keys():
            return p+" keys "+str(sorted(a.keys()^b.keys()))
        keys=a.keys()
    elif isinstance(a,list):
        if len(a)!=len(b):
            return p+f" length {len(a)} != {len(b)}"
        keys=range(len(a))
    else:
        return "" if a==b else p+f" expected {a}, got {b}"
    for k in keys:
        error=difference(a[k],b[k],p+"."+str(k))
        if error:
            return error
    return ""


def token_archive(root,revision):
    if root is None:
        return {}
    require(re.fullmatch("[a-f0-9]{40}",revision),"invalid pinned revision")
    data=subprocess.check_output(["git","-C",root,"archive","--format=tar",revision,"cards/tokenscripts"])
    templates={}
    with tarfile.open(fileobj=io.BytesIO(data)) as stream:
        for e in stream:
            if e.isfile() and e.name.endswith(".txt"):
                key=Path(e.name).stem
                require(key not in templates,"duplicate token key")
                templates[key]=stream.extractfile(e).read().decode("utf-8-sig")
    require(templates,"empty token catalog")
    return templates


def context_costs(plan,lines,sample):
    """Supply a legal payment for local probes. Matrix branches remain separate."""
    if plan.get("activation") or plan.get("payment") or sample.get("paidCard"):
        return
    mine=sample["fixture"]["players"][0]
    for line in lines:
        if line=="K:Convoke" and plan["metric"]=="paid" and mine["battlefield"].count("Gigantosaurus")==1:
            sample["convokeCreature"]="Gigantosaurus"
        if line.startswith("K:AlternateAdditionalCost:"):
            alternatives=line.split(":")[2:]
            for i,cost in enumerate(alternatives):
                if cost.isdigit() and 0<int(cost)<=10:
                    mine["battlefield"].extend(["Plains"]*int(cost))
                    sample.update(chooseExtra=i,checkMinimum=True)
                elif cost=="Discard<1/Card>":
                    mine["hand"].append("Forest")
                    sample["players"][0][3]+=1
                    sample.update(chooseExtra=i,discardExtra="Forest")
                elif m:=re.fullmatch(r"PayLife<([1-9]\d?)>",cost):
                    sample["players"][0][0]-=int(m[1])
                    sample.update(chooseExtra=i,payExtra=int(m[1]))
                else:
                    continue
                break
        if line.startswith("S:Mode$ RaiseCost "):
            d=fields(line[2:])
            d.pop("Description",None)
            amount=d.pop("Amount","")
            if (d==dict(Mode="RaiseCost",ValidCard="Card.Self",Type="Spell",ValidTarget="Creature",EffectZone="All")
                and amount.isdigit() and 0<int(amount)<=12 and (sample.get("object") or {}).get("title")=="Gigantosaurus"):
                mine["battlefield"].extend(["Plains"]*int(amount))
                sample["checkMinimum"]=True


def context_layers(plan,samples):
    """Derive effects on the probe creatures and tokens for main-phase contexts."""
    from matrix_model import token
    lines=plan["script"].splitlines()
    static=[fields(l[2:]) for l in lines if l.startswith("S:Mode$ Continuous ")]
    defs={l.split(":",2)[1]:l.split(":",2)[2] for l in lines if l.startswith("SVar:") and l.count(":")>=2}
    rules=[fields(l[2:]) for l in lines if l.startswith("T:")]
    from matrix_context import followups
    for sample in list(samples):
        if "ops" in plan:
            samples.extend(followups(plan,sample,lines,defs,rules))
        context_costs(plan,lines,sample)
        created=sample.get("created")
        if not created and not static:
            continue
        bodies={}
        for key,piece in sample["pieces"].items():
            if piece["zone"]!="Battlefield" or piece["pt"][0] is None:
                continue
            tags=set(lines[2][6:].split() if key=="source" else ["Creature","Dinosaur"])
            tags.add("OppCtrl" if key=="foe" else "YouCtrl")
            if not piece["tapped"]:
                tags.add("untapped")
            if key!="source":
                tags.add("Other")
            tags.add("!attacking")
            bodies[key]=(tags,piece["pt"],None)
        if created and created["key"]!="c_a_treasure_sac":
            try:
                _,p,t,_,words=token({"TokenScript":created["key"]},1)[0]
            except ValueError:
                continue
            tags={"Creature","token","Other","YouCtrl" if not created["seat"] else "OppCtrl","!attacking"}
            for tag in created["key"].split("_")[3:]:
                if tag not in ("flying","vigilance"):
                    tags.add("Artifact" if tag=="a" else tag.capitalize())
            if not created["tapped"]:
                tags.add("untapped")
            bodies["token"]=(tags,[p,t],words)
            for trigger in rules:
                if trigger.get("Mode")!="ChangesZone":
                    continue
                body=dict(trigger)
                action=fields(defs.get(body.pop("Execute",""),""))
                body.pop("TriggerDescription",None)
                selector=body.pop("ValidCard","")
                if (body==dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",TriggerZones="Battlefield")
                    and selector.endswith(".Other+YouCtrl") and selector.split(".")[0] in tags and "YouCtrl" in tags
                    and action.get("DB")=="GainLife" and action.get("Defined")=="You" and len(action)==3
                    and action.get("LifeAmount","").isdigit()):
                    sample["players"][0][0]+=created["n"]*int(action["LifeAmount"])
        for rule in static:
            if set(rule)-{"Mode","Affected","Condition","Description","AddPower","AddToughness","AddKeyword"}:
                continue
            if rule.get("Condition","PlayerTurn")!="PlayerTurn":
                continue
            delta=[rule.get(k,"0") for k in ("AddPower","AddToughness")]
            words=rule.get("AddKeyword","").split(" & ") if "AddKeyword" in rule else []
            if set(words)-{"Haste","Flying","Vigilance"}:
                continue
            arms=rule.get("Affected","").split(",")
            if arms==["Card.Self"] and delta==["X","X"] and defs.get("X")=="Count$Valid Artifact.YouCtrl":
                if not created or created["key"]!="c_a_treasure_sac" or created["seat"]!=0:
                    continue
                if any(n not in ("Gigantosaurus",plan["name"],"Forest","Swamp","Island","Mountain","Plains")
                       for n in sample["fixture"]["players"][0]["battlefield"]):
                    continue
                arms=["Self"]
                delta=[str(created["n"])]*2
            if not all(v.isdigit() for v in delta):
                continue
            for key,(tags,pt,kw) in bodies.items():
                if key=="source":
                    tags.add("Self")
                if not any(set(re.split(r"[.+]",arm))<=tags for arm in arms):
                    continue
                pt[0]+=int(delta[0])
                pt[1]+=int(delta[1])
                if key=="token":
                    kw.extend(words)
                    created["modified"]=dict(pt=pt,keys=sorted(set(kw)))
                elif sample["expiry"] and "Condition" not in rule:
                    end=sample["pieces"][key]["end"]
                    end[0]+=int(delta[0])
                    end[1]+=int(delta[1])


def verify_context_controls(folder,cases,results,runner):
    """Prove that each new assertion can reject a wrong state in the actual runner."""
    controls={}
    def add(tag,case,sample,reason,mutate):
        if tag in controls:
            return
        bad=deepcopy(sample)
        mutate(bad)
        controls[tag]=dict(id=tag,plan=case["plan"],samples=[bad]),reason
    for key,c in cases.items():
        if c["plan"]["mode"]!="context" or results[key]["error"] is not None:
            continue
        for s in c["samples"]:
            if (s.get("created") or {}).get("modified"):
                add("continuous token",c,s,"adjusted token stats",
                    lambda b:b["created"]["modified"]["pt"].__setitem__(0,99))
            if s.get("depth")==2:
                add("trigger depth",c,s,"action stack",lambda b:b.update(depth=1))
            if s.get("poison"):
                add("infect",c,s,"assertion",lambda b:b.update(poison=[20,20]))
            if s.get("optional") is True:
                add("optional draw",c,s,"player 0",lambda b:b.update(optional=False))
            if s.get("payExtra"):
                add("life paid",c,s,"assertion",lambda b:b.update(payExtra=99))
            if "R:Event$ Mill " in c["plan"]["script"] and s["players"][1][2]==48:
                add("no mill event",c,s,"player 1",lambda b:b["players"][1].__setitem__(2,44))
    if not controls:
        return 0
    path=folder/"context-controls.jsonl"
    path.write_bytes(b"".join(encode(data)+b"\n" for data,_ in controls.values()))
    res=subprocess.run([runner,path],capture_output=True,check=True,timeout=90)
    checked=[json.loads(line) for line in res.stdout.splitlines()]
    require([r["id"] for r in checked]==list(controls),"missing context control")
    (folder/"context-controls.json").write_bytes(encode(checked))
    for r in checked:
        require(r["done"]==0 and controls[r["id"]][1] in (r["error"] or ""),"unexpected control "+str(r))
    return len(checked)


def components(folder,inventory,scripts,runner,signature):
    # Old cohorts stay immutable. Run source-specific tests under a separate
    # diagnostic cache, including the hash of the pinned dependency tree.
    folder.mkdir(parents=True,exist_ok=True)
    parents,cases=lab.compile_all(map(json.loads,inventory.splitlines()),scripts,context_model=context_layers)
    results=lab.execute(runner,folder,cases,signature)
    lab.compose_cases.verify_controls(folder,runner,cases,results,encode)
    lab.report(folder,parents,cases,results)
    lab.compose_cases.diagnose(folder,parents,cases,results,scripts,write_rows)
    controls=verify_context_controls(folder,cases,results,runner)
    return dict(total=len(results),review=sum(r["error"] is not None for r in results.values()),
                samples=sum(len(c["samples"]) for c in cases.values()),completed=sum(r["done"] for r in results.values()),
                context_controls=controls)


def verified_sources(inv,scripts):
    # The eight original scripts are loaded from the bridge, like catalog.py.
    pool=dict(scripts)
    for path in sorted(Path(__file__).with_name("cards").glob("*.txt")):
        raw=path.read_text(encoding="utf-8").strip()
        name=raw.splitlines()[0].removeprefix("Name:")
        pool[name]=raw
    counts=Counter()
    for c in map(json.loads,inv.splitlines()):
        counts[c["status"]]+=1
        if c["status"] in ("active","candidate"):
            name=c["name"]
            require(name in pool and sha(pool[name].encode())==c["script_sha256"],"source identity "+name)
    return pool,counts


def remediation(error):
    for pattern,reason in (
        ("付不起|overpayment","支付方式和资源边界"),
        ("现在不能施放","施放时机和场面限制"),
        ("interaction","额外选择和响应"),
        ("action stack","额外触发和堆叠顺序"),
        ("size |battlefield","持续效应和区域变化"),
        ("player ","牌手资源和替代效应"),
    ):
        if re.search(pattern,error):
            return reason
    return "逐步状态对照"


def report_gaps(folder,inventory,rows,components,signature):
    import csv
    passed=Counter(r["name"] for r in rows if r["status"]=="pass")
    gaps={}
    missing=set()
    for r in rows:
        if r["status"]=="unmodeled":
            gaps.setdefault((r["baseline"],r["error"]),set()).add(r["name"])
            missing.add(r["name"])
    with (folder/"矩阵缺口.csv").open("w",encoding="utf-8-sig",newline="") as f:
        out=csv.writer(f)
        out.writerow(["范围","未建模原因","涉及牌名数","示例"])
        for (state,why),names in sorted(gaps.items(),key=lambda kv:(-len(kv[1]),kv[0])):
            out.writerow([state,why,len(names)," / ".join(sorted(names)[:4])])
    with (folder/"components"/"需复核.csv").open(encoding="utf-8-sig",newline="") as f:
        issues=list(csv.DictReader(f))
    with (folder/"待修路径.csv").open("w",encoding="utf-8-sig",newline="") as f:
        out=csv.writer(f)
        out.writerow(["来源","英文名","建议检查","效果","错误","同名通过的矩阵场景数","用例"])
        for r in issues:
            out.writerow(["组件",r["英文名"],remediation(r["首个异常"]),r["效果"],r["首个异常"],
                          passed[r["英文名"]],r["用例"]])
        for r in rows:
            if r["status"]=="review":
                out.writerow(["矩阵",r["name"],remediation(r["error"]),r["effect"],r["error"],
                              passed[r["name"]],r["id"]])
    failed=sum(r["status"]=="review" for r in rows)
    report=dict(scope="diagnostic_only",signature=signature,inventory=inventory,components=components,
                passed_names=len(passed),passed_scenarios=sum(passed.values()),failed_scenarios=failed,
                partial_names=len(passed.keys() & missing),unmodeled_names=len(missing),
                out_of_scope=inventory["active"]+inventory["candidate"]-len({r["name"] for r in rows}),
                open=bool(failed or missing or components["review"]))
    (folder/"summary.json").write_bytes(encode(report))
    return report


def run(batch,scripts,runner,folder,root=None):
    folder.mkdir(parents=True,exist_ok=True)
    inv=(batch/"cards.jsonl").read_bytes()
    plan=json.loads((batch/"plan.json").read_bytes())
    require(plan["tests_run"] and sha(inv)==plan["inventory_sha256"],"stale inventory")
    templates=token_archive(root,plan["engine"])
    with TemporaryDirectory(dir=folder) as temporary:
        table=(Path(temporary)/"tokens.json").resolve()
        table.write_bytes(encode(templates))
        old=os.environ.get("MTGB_SA_DIAGNOSTIC_TOKENS")
        os.environ["MTGB_SA_DIAGNOSTIC_TOKENS"]=str(table)
        try:
            return scan(inv,scripts,runner,folder,plan,sha(table.read_bytes()))
        finally:
            if old is None:
                os.environ.pop("MTGB_SA_DIAGNOSTIC_TOKENS",None)
            else:
                os.environ["MTGB_SA_DIAGNOSTIC_TOKENS"]=old


def in_scope(script):
    return bool(re.search("^Types:(?:Instant|Sorcery)\\b|^S:Mode\\$ Continuous |^T:Mode\\$ (?:LifeGained|ChangesZone|SpellCast) ",script,re.M))


def scan(inv,scripts,runner,folder,plan,token_hash):
    scripts,inventory=verified_sources(inv,scripts)
    rows,items,expected=[],{},{}
    for c in map(json.loads,inv.splitlines()):
        if c["status"] not in ("candidate","active"):
            continue
        name=c["name"]
        script=scripts.get(name,"")
        if not in_scope(script):
            continue
        def note(route="",effect="",key="",error=""):
            rows.append(dict(name=name,baseline=c["status"],route=route,effect=effect,id=key,error=error))
        try:
            for label,shape,pair in proposals(name,script):
                if not pair:
                    note(label,error=shape)
                    continue
                s,e=pair
                key=sha(encode([c["script_sha256"],s,e]))
                if key not in items:
                    items[key]=dict(id=key,script=script,scenario=s)
                    expected[key]=e
                    note(label,shape,key)
        except ValueError as why:
            note(error=str(why))
    require(items,"empty matrix")
    signature=dict(runner=sha(runner.read_bytes()),engine=plan["engine"],inventory=sha(inv),tokens=token_hash)
    outstanding=components(folder/"components",inv,scripts,runner,signature)
    old=folder/"checks.json"
    cache=json.loads(old.read_bytes()) if old.is_file() else {}
    good=set(cache.get("ok",[])) if cache.get("signature")==signature else set()
    pending=[v for k,v in items.items() if k not in good]
    print("scenarios",len(items),"pending",len(pending),flush=True)
    records={}
    if pending:
        path=folder/"pending.jsonl"
        path.write_bytes(b"".join(encode(row)+b"\n" for row in pending))
        proc=subprocess.run([runner,path],capture_output=True,check=True,timeout=240)
        records_list=[json.loads(line) for line in proc.stdout.splitlines()]
        require([r["id"] for r in records_list]==[v["id"] for v in pending],"incomplete matrix")
        records={r["id"]:r for r in records_list}
    require(signature["runner"]==sha(runner.read_bytes()),"runner changed")
    passed=[]
    rejected=[]
    for row in rows:
        k=row["id"]
        if not k:
            row["status"]="unmodeled"
            continue
        if k in records:
            item=records[k]
            row["error"]=item["error"] if "error" in item else difference(expected[k],item["actual"])
        if row["error"]:
            row["status"]="review"
            rejected.append(dict(case=items[k],expected=expected[k],result=records[k]))
        else:
            row["status"]="pass"
            passed.append(k)
    require(len(passed)+len(rejected)==len(items),"accounting")
    write_rows(folder/"scenarios.csv",rows)
    (folder/"review.jsonl").write_bytes(b"".join(encode(r)+b"\n" for r in rejected))
    summary={}
    for state in ("active","candidate"):
        part=[r for r in rows if r["baseline"]==state]
        summary[state]=dict(scenarios=dict(Counter(r["status"] for r in part if r["id"])),
            names=len({r["name"] for r in part}),unmodeled=sum(r["status"]=="unmodeled" for r in part),
            checked_rejections=sum(len(expected[r["id"]]["reject"]) for r in part if r["status"]=="pass"))
    tmp=old.with_suffix(".tmp")
    tmp.write_bytes(encode(dict(scope="diagnostic_only",signature=signature,ok=passed,summary=summary)))
    tmp.replace(old)
    print(summary)
    report=report_gaps(folder,inventory,rows,outstanding,signature)
    print(outstanding["review"],"component probes require review",report["unmodeled_names"],"names with unmodeled paths")
    if rejected:
        raise SystemExit("See review.jsonl")
    return report


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline",type=int)
    p.add_argument("scripts",type=Path)
    p.add_argument("runner",type=Path)
    p.add_argument("--source-root",type=Path,help="Read token dependencies from the baseline Git tree only")
    p.add_argument("--strict",action="store_true",help="Fail on any open probe or unmodeled path within the selected scope")
    a=p.parse_args()
    result=run(lab.BASE/f"batch{a.baseline}", json.loads(a.scripts.read_bytes()),a.runner.resolve(),
        lab.BASE/"automation"/f"baseline{a.baseline}",a.source_root)
    if a.strict and result["open"]:
        raise SystemExit("Open paths in summary.json")
