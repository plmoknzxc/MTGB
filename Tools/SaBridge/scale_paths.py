"""Compile numeric effects with explicit field, scope and continuation contracts."""
import re
from quantity_plan import factor, fields, effect

METRICS = {
    "ValidHand Card.YouOwn/Twice":"hand.Times2",
    "ValidGraveyard Instant.YouOwn,Sorcery.YouOwn":"spells.base",
    "ValidGraveyard Arcane.YouOwn":"arcane.base",
    "ValidGraveyard Card.namedRite_of_Flame/Plus.2":"copies.Plus2",
    "ValidGraveyard Card.namedMuscle Burst/Plus.3":"copies.Plus3",
    "ValidGraveyard Card.YouOwn+namedCompound Fracture/Plus.1":"mineCopies.Plus1",
    "ValidGraveyard Card.namedLife Burst/Plus.1/Times.4":"copies.plusFour",
    "ValidGraveyard Card.YouOwn$CardTypes":"types.base",
    "ValidGraveyard Card.nonLand+YouOwn$DifferentCardManaCost":"yardValues.base",
    "Valid Permanent.Artifact+YouCtrl,Permanent.Enchantment+YouCtrl":"glitter.base",
    "Valid Enchantment.Other/Times.2":"otherEnchants.Times2",
    "Valid Enchantment.YouCtrl":"myEnchants.base",
    "Valid Creature.YouCtrl+!EnchantedBy":"exceptHost.base",
    "Valid Creature.Other":"otherBodies.base",
    "Valid Creature.Green+YouCtrl":"myGreen.base",
    "Valid Creature.Black+OppCtrl":"theirBlack.base",
    "Valid Creature.White+TargetedPlayerCtrl/Times.2":"theirWhite.Times2",
    "Valid Permanent.White+TargetedPlayerCtrl,Permanent.Blue+TargetedPlayerCtrl/Times.2":"theirAzorius.Times2",
    "ValidGraveyard Creature.ControlledBy EnchantedController":"yard.Creature.base",
    "Valid Creature.YouCtrl$DifferentCardPower":"powerKinds.base",
    "Valid Permanent.YouCtrl$Colors":"colors.base",
    "Valid Permanent.nonLand+YouCtrl$DifferentCardManaCost":"values.base",
    "Valid Permanent.YouCtrl$GreatestCardManaCost":"highest.base",
    "Valid Artifact.YouCtrl$GreatestCardManaCost":"highArtifact.base",
    "Valid Permanent.Historic+YouCtrl$GreatestCardManaCost":"highArtifact.base",
    "Valid Creature.Other+YouCtrl$GreatestCardToughness":"toughest.base",
    "Valid Dinosaur.YouCtrl$GreatestCardPower/LimitMin.2":"dinosaur.base",
    "Valid Land.nonBasic+ControlledBy TargetedController":"nonbasic.base",
    "ValidLibrary Card.YouOwn":"library.base",
    "Domain/Negative":"domain.negative",
    "Devotion.Green":"devotion.G.base", "Devotion.Black":"devotion.B.base",
    "Devotion.Red":"devotion.R.base", "Devotion.White":"devotion.W.base",
    "Party":"party.base", "Converge":"converge.base", "Adamant.Red.4.3":"adamant.base",
    "xPaid":"paid.base","xPaid/Plus.3":"paid.Plus3",
    "Landfall.4.2":"landfall.pump.base","Landfall.8.4":"landfall.gain.base",
    "Delirium.3.2":"delirium.base", "Hellbent.13.3":"hellbent.base",
}
KEYWORDS = {"none","First Strike","Flying","Menace","Trample","Vigilance",
            "First Strike & Trample","Hexproof & Indestructible"}


def keyword(raw):
    if raw not in KEYWORDS:
        raise ValueError("附加关键字")
    return raw.replace(" & ","+").replace(" ","")


def compile_effect(event, node, tail):
    node.pop("TgtPrompt",None)
    kind = {"enter":"DB","cast":"SP","static":"Mode","aura":"Mode"}[event]
    op = node[kind]
    if event=="aura":
        if op!="Continuous" or node.pop("Affected",None)!="Creature.EnchantedBy":
            raise ValueError("灵气结附范围")
        kw = keyword(node.pop("AddKeyword","none"))
        delta = effect(node,"static")
        if not delta.startswith("add."):
            raise ValueError("灵气修正")
        return "attach.body."+delta[4:]+"."+kw
    if op=="Pump":
        if node.get("IsCurse")=="True":
            del node["IsCurse"]
        kw = keyword(node.pop("KW","none"))
        return effect(node,event).rsplit(".",1)[0]+"."+kw
    if op=="PutCounter" and node.get("CounterType")=="P1P1" and node.get("CounterNum")=="X":
        if len(node)==4:
            if node.get("Defined")=="Self" and event=="enter":
                return "counter.self"
            if node.get("ValidTgts") in ("Creature","Creature.YouCtrl"):
                return "counter.ally" if "." in node["ValidTgts"] else "counter.body"
    if node=={"SP":"SetLife","Defined":"You","LifeAmount":"X"}:
        return "setLife.self"
    if node=={"SP":"Mill","ValidTgts":"Player","NumCards":"X"}:
        return "mill.player"+tail
    if op=="DealDamage" and node.get("ValidTgts")=="Player" and len(node)==3 and node.get("NumDmg")=="X":
        return "DealDamage.player"+tail
    if node==dict(SP="DamageAll",ValidCards="Creature.withFlying",NumDmg="X"):
        return "flyers"
    return effect(node,event)+tail


def propose(script):
    ls=script.strip().splitlines()
    if len(ls)<5 or not ls[0].startswith("Name:"):
        raise ValueError("脚本不完整")
    if not re.fullmatch(r"ManaCost:(X )?(\d+ )?([WUBRG] )*[WUBRG]|ManaCost:\d+",ls[1]):
        raise ValueError("额外或混合法术力费用")
    aura=ls[2]=="Types:Enchantment Aura"
    body="Creature" in ls[2].split(":")[1].split()
    if body and not re.fullmatch(r"PT:[0-9*]+/[0-9*]+",ls[3]):
        raise ValueError("特殊身材")
    if not body and not aura and not re.fullmatch(r"Types:(Instant|Sorcery)( Arcane)?",ls[2]):
        raise ValueError("其他永久物")
    if not ls[-1].startswith("Oracle:"):
        raise ValueError("缺牌面文字")
    ops={}
    keys=[]
    for line in ls[4 if body else 3:-1]:
        k,_,v=line.partition(":")
        if k=="K":
            if v.startswith("etbCounter:P1P1:X") and body:
                if v!="etbCounter:P1P1:X" and not v.startswith("etbCounter:P1P1:X:no Condition:"):
                    raise ValueError("条件进场指示物")
                k="etb"
            elif (body and v in {"Haste","Flash","Flying","Vigilance","Trample","Reach","Menace"}) or (aura and v in {"Flash","Enchant:Creature"}):
                keys.append(v)
                continue
            else:
                raise ValueError("其他关键词或额外费用")
        if k=="SVar":
            ident,_,v=v.partition(":")
            k+=":"+ident
        if k in ops:
            raise ValueError("多组事件或异能")
        ops[k]=v
    if len(set(keys))!=len(keys) or aura and "Enchant:Creature" not in keys:
        raise ValueError("关键词数量或结附类型")
    raw=ops.pop("SVar:X","").removeprefix("Count$")
    if "SVar:X:Count$"+raw not in ls or not raw:
        raise ValueError("计数表达式")
    metric=METRICS.get(raw) or factor(raw)
    if metric.startswith("paid.")!=ls[1].startswith("ManaCost:X "):
        raise ValueError("X 费用来源")
    if list(ops)==["etb"]:
        if "+1/+1 counter" not in ls[-1]:
            raise ValueError("进场指示物说明")
        return ["qty:"+metric+":static.counter.self"]
    if body and "T" in ops:
        event="enter"
        t=fields(ops.pop("T"))
        ref=t.pop("Execute","")
        desc=t.pop("TriggerDescription","")
        if t!=dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",ValidCard="Card.Self"):
            raise ValueError("条件触发或其他触发时机")
        node=fields(ops.pop("SVar:"+ref,""))
    else:
        event="aura" if aura else "static" if body else "cast"
        node=fields(ops.pop("A" if event=="cast" else "S",""))
        desc=node.pop("SpellDescription" if event=="cast" else "Description","")
    rule=ls[-1][7:].replace(r"\n"," ")
    wording=desc.replace("CARDNAME",ls[0][5:]).replace(r"\n"," ")
    if not wording or rule.count(wording)!=1:
        raise ValueError("说明与牌面不符")
    rest=re.sub(r"\([^()]*\)","",rule.replace(wording,"")).lower().replace(","," ")
    if sorted(rest.split())!=sorted(" ".join(keys).lower().replace(":"," ").split()):
        raise ValueError("关键词或额外效果与牌面不符")
    tail=""
    if "SubAbility" in node:
        part=fields(ops.pop("SVar:"+node.pop("SubAbility"),""))
        if node.get("SP") in ("DealDamage","Mill") and part==dict(DB="GainLife",Defined="You",LifeAmount="X"):
            tail=".gain"
        elif node.get("SP")=="GainLife" and part==dict(DB="Draw",Defined="You",NumCards="X"):
            tail=".draw"
        elif node.get("SP")=="Draw" and part==dict(DB="LoseLife",Defined="You",LifeAmount="X"):
            tail=".lose"
        else:
            raise ValueError("后续效果")
    if ops:
        raise ValueError("其他未覆盖组件")
    try:
        result=compile_effect(event,node,tail)
    except KeyError as e:
        raise ValueError("异能入口") from e
    return ["qty:"+metric+":"+event+"."+result]
