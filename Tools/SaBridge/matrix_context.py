"""Derive secondary expectations for isolated context probes, never promote them."""
from copy import deepcopy
import re
from quantity_plan import fields


def followups(plan,sample,lines,defs,rules):
    if not plan["ops"]:
        return
    me,other=sample["players"]
    pieces=sample["pieces"]
    src=pieces.get("source")
    goal=sample["target"]
    board=sample["fixture"]["players"][0]["battlefield"]
    op=plan["ops"][0]["op"]
    def increase(n):
        src["counters"]+=n
        for field in ("pt","end"):
            src[field]=[x+n for x in src[field]]
    if "K:Cipher" in lines:
        sample["cipher"]=True
    if "K:Demonstrate" in lines:
        sample.update(depth=2,optional=False)
    if op=="DealDamage" and "K:Lifelink" in lines and goal=="B":
        me[0]+=50-other[0]
    if op=="DealDamage" and "K:Infect" in lines and plan["activation"]:
        if goal in ("A","B"):
            p=me if goal=="A" else other
            sample["poison"]=[50-me[0],50-other[0]]
            p[0]=50
        elif goal in ("mine","foe"):
            row=pieces[goal]
            row["pt"]=[x-row["damage"] for x in row["pt"]]
            row["minus"]=row["damage"]
            row["damage"]=0
    for line in lines:
        if src and line.startswith("K:etbCounter:P1P1:X:no Condition:") and defs.get("X")=="Count$xPaid":
            increase(sample["x"])
        if line.startswith("R:Event$ "):
            rule=fields(line[2:])
            ref=rule.pop("ReplaceWith","")
            rule.pop("Description",None)
            action=fields(defs[ref]) if ref in defs else {}
            if (op=="Draw" and rule==dict(Event="Draw",ActiveZones="Battlefield",ValidPlayer="You")
                and action==dict(DB="Dig",Defined="You",DigNum="1",ChangeNum="All",DestinationZone="Exile",ExileFaceDown="True")):
                n=48-me[2]
                me[1]-=n
                me[4]+=n
            if (op=="Mill" and rule==dict(Event="Mill",ActiveZones="Battlefield",ValidPlayer="Player.Opponent")
                and action.get("DB")=="ReplaceEffect" and action.get("VarName")=="Number" and other[2]<48):
                m=re.fullmatch(r"ReplaceCount\$Number/Plus\.(\d+)",defs.get(action.get("VarValue"),""))
                if m:
                    other[2]-=int(m[1])
                    other[3]+=int(m[1])
        if line.startswith("S:Mode$ CantBeCast ") and "IsPresent$ Vampire.YouCtrl | PresentCompare$ LT2 " in line:
            board.extend(["Vampire Noble"]*2)
            sample["threshold"]="Vampire Noble"
        if line.startswith("S:Mode$ CantBeCast ") and "IsPresent$ Creature.attackingYou | PresentCompare$ EQ0 " in line:
            sample["duringAttack"]=True
            sample["fixture"]["start"]["active"]=1
            pieces["foe"]["tapped"]=True
        if line.startswith("S:Mode$ Continuous | Affected$ Card.Self | RemoveType$ Creature | ") and "SVarCompare$ LT5" in line and "Count$Devotion.Red" in defs.values() and src:
            src["pt"]=src["end"].copy()
            sample["notCreature"]=True
        if "AddAbility$ " in line and "Affected$ Artifact.YouCtrl" in line and any("AB$ Mana | Cost$ T | Produced$ Any | RestrictValid$ " in v for v in defs.values()):
            sample["grantedMana"]=True
        if line.startswith("S:Mode$ RaiseCost ") and not plan.get("payment"):
            cost=fields(line[2:]).get("Cost","")
            if cost=="Sac<1/Creature,Planeswalker/creature or planeswalker>":
                board.append("Vampire Noble")
                sample["payObject"]="Vampire Noble"
                me[3]+=1
            if cost=="AddCounter<1/M1M1/Creature.YouCtrl>":
                board.append("Vampire Noble")
                sample.update(payObject="Vampire Noble",minusPrice=True)
            if cost=="Sac<All/Permanent.YouCtrl/permanents you control> Discard<0/Hand>":
                sample["payAll"]=True
                sample["fixture"]["players"][0]["hand"].append("Forest")
                pieces["mine"]["zone"]="Graveyard"
                me[3]+=len(board)+1
            if cost=="Exile<1/Creature>":
                board.append("Vampire Noble")
                sample.update(payObject="Vampire Noble",exilePrice=True)
                me[4]+=1
            if cost=="ExileFromGrave<X/Card>" and sample["x"]:
                sample["fixture"]["players"][0]["graveyard"]+=["Forest"]*sample["x"]
                sample["payGrave"]=sample["x"]
                me[4]+=sample["x"]
    for rule in rules:
        ref=rule.get("Execute")
        if not ref or ref not in defs:
            continue
        action=fields(defs[ref])
        kind=rule.get("Mode")
        ability=action.get("DB")
        if kind=="SpellCast" and rule.get("ValidCard","").split("+")[0]=="Card.Self" and ability=="CopySpellAbility" and "CheckSVar" not in rule:
            # Even zero copies start by putting a trigger on the stack.
            sample["depth"]=2
            if action.get("IsPresent")=="Artifact.YouCtrl" and set(board)&{"Bone Saw","Fervor"}:
                sample["retarget"]=True
                pieces["foe"]["zone"]="Hand"
                other[1]+=1
                sample["created"]["n"]+=1
        if kind=="Always" and rule.get("IsPresent")=="Island.YouCtrl" and rule.get("PresentCompare")=="EQ0" and "Island" not in board:
            board.append("Island")
        if kind=="CommitCrime" and src and goal=="B" and action==dict(DB="PutCounter",Defined="Self",CounterType="P1P1",CounterNum="1"):
            sample["depth"]=2
            increase(1)
        if kind=="Drawn" and op=="Draw" and ability=="DealDamage" and action.get("ValidTgts")=="Any" and action.get("NumDmg")=="1":
            sample["followTarget"]=True
            other[0]-=48-me[2]
        if kind=="DamageDone" and op=="DealDamage" and goal in ("A","B") and rule.get("ValidTarget")=="Player" and "Card.Self" in rule.get("ValidSource","").split(","):
            if ability=="Dig" and action.get("DestinationZone")=="Exile" and action.get("DigNum")=="1":
                me[2]-=1
                me[4]+=1
            if ability=="Draw" and rule.get("OptionalDecider")=="You" and action.get("NumCards")=="1":
                sample["optional"]=True
                me[2]-=1
                me[1]+=1
        if kind=="Sacrificed" and rule.get("ValidCard")=="Card.token" and action==dict(DB="Pump",Defined="Self",KW="Flying"):
            sample["sacrificeFlying"]=True
        if kind=="Phase" and rule.get("Phase")=="End of Turn" and src and action==dict(DB="ChangeZone",Defined="Self",Origin="Battlefield",Destination="Hand"):
            sample["returnEnd"]=True
        if kind=="ChangesZoneAll" and rule.get("Origin")=="Library" and rule.get("Destination")=="Graveyard" and rule.get("ValidCards")=="Card.YouOwn" and op=="Mill" and src and me[2]<48 and ability=="Pump" and action.get("Defined")=="Self":
            src["pt"]=[x+int(action.get(k,"0")) for x,k in zip(src["pt"],("NumAtt","NumDef"))]
            sample["expiry"]=True
        if (kind=="ChangesZone" and src and rule.get("Destination")=="Battlefield" and rule.get("ValidCard") in ("Card.Self","Card.Self+!escaped")
                and ability=="Sacrifice" and action.get("Defined")=="Self" and not plan["activation"]):
            sample["order"]=True
            if action.get("ConditionManaNotSpent") in (None,"U") and "Island" not in board:
                src["zone"]="Graveyard"
                me[3]+=1
        if (kind=="ChangesZone" and src and rule.get("Origin")=="Battlefield" and rule.get("Destination")=="Graveyard" and rule.get("ValidCard")=="Creature.OppCtrl"
                and op=="Destroy" and goal=="foe" and ability=="ChangeZone" and action.get("Destination")=="Exile" and action.get("Defined")=="TriggeredNewCardLKICopy"):
            pieces["foe"]["zone"]="Exile"
            other[3]-=1
            other[4]+=1
            step=defs.get(action.get("SubAbility"),"")
            if "Vampire" in lines[2].split() and "DB$ PutCounterAll | ValidCards$ Vampire.YouCtrl | CounterType$ P1P1 | CounterNum$ 1"==step:
                increase(1)
    if sample.get("optional") is True:
        decline=deepcopy(sample)
        decline["optional"]=False
        decline["players"][0][1]-=1
        decline["players"][0][2]+=1
        return [decline]
    if sample.get("order"):
        reverse=deepcopy(sample)
        reverse["reverse"]=True
        return [reverse]
    return []
