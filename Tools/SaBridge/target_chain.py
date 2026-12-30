"""Single-target effects. Require the complete chain to match the printed instructions."""
import re
import permanent_chain
import combat_batch
import batch76
import complex_mana
import events99
import upkeep100
import alternatives101
import skills102
import actions103
import mix104
import branches105
import batch78
import batch79
import batch81
import batch82
import batch83
import mechanism_reuse
from activated import split_sacrifice, SAC_CHOICES
from modular import KEYS, fields, localized

TARGETS = {
    "Creature": "target creature",
    "Creature.YouCtrl": "target creature you control",
    "Creature.OppCtrl": "target creature an opponent controls",
    "Creature.Other": "another target creature",
    "Artifact": "target artifact", "Land": "target land",
    "Enchantment": "target enchantment", "Permanent": "target permanent",
    "Permanent.nonLand": "target nonland permanent",
    "Artifact,Enchantment": "target artifact or enchantment",
    "Creature.Other+YouCtrl":"another target creature you control",
    "Creature.YouCtrl+Other":"another target creature you control",
    "Artifact,Creature":"target artifact or creature",
    "Creature,Artifact":"target creature or artifact",
    "Any":"any target", "Player":"target player", "Opponent":"target opponent",
}
TARGETS.update({
    "Player,Planeswalker":"target player or planeswalker",
    "Opponent,Planeswalker":"target opponent or planeswalker",
    "Creature,Planeswalker":"target creature or planeswalker",
    "Artifact.Other":"another target artifact",
    "Artifact.nonCreature":"target noncreature artifact",
    "Creature.nonArtifact":"target nonartifact creature", "Creature.nonBlack":"target nonblack creature",
    "Creature.withFlying":"target creature with flying", "Creature.withoutFlying":"target creature without flying",
    "Permanent.nonLand+OppCtrl":"target nonland permanent an opponent controls",
    "Permanent.Other":"another target permanent","Permanent.YouCtrl":"target permanent you control",
    "Creature,Land":"target creature or land","Artifact,Land":"target artifact or land",
    "Artifact,Creature,Land":"target artifact, creature, or land",
    "Artifact,Creature,Enchantment":"target artifact, creature, or enchantment",
})
COMBAT_TARGETS = {
    "Creature.attacking": "target attacking creature",
    "Creature.blocking": "target blocking creature",
    "Creature.attacking,Creature.blocking": "target attacking or blocking creature",
    "Creature.tapped": "target tapped creature",
    "Creature.tapped+OppCtrl": "target tapped creature an opponent controls",
    "Creature.wasDealtDamageThisTurn": "target creature that was dealt damage this turn",
    "Creature.OppCtrl+wasDealtDamageThisTurn": "target creature an opponent controls that was dealt damage this turn",
}
TARGETS.update(COMBAT_TARGETS)
for color in ("White","Blue","Black","Red","Green"):
    TARGETS["Creature."+color]="target "+color.lower()+" creature"
for n in range(1,6):
    for pred,word in (("LE","less"),("GE","greater")):
        TARGETS[f"Creature.power{pred}{n}"]=f"target creature with power {n} or {word}"
TRIBAL={}
for tribe in permanent_chain.TRIBES | set("Bird Dwarf Kavu Cleric Beast Wizard Dragon Insect Faerie Knight Horse Rat Saproling Treefolk Orc Samurai".split()):
    for head in (tribe, "Creature."+tribe, tribe+".Creature"):
        for flag,adj,suffix in [("","target ",""),("YouCtrl","target "," you control"),("Other","another target ","")]:
            ident=head+(("+" if "." in head else ".")+flag if flag else "")
            TRIBAL[ident]=tribe
            TARGETS[ident]=adj+tribe.lower()+(" creature" if "Creature" in head else "")+suffix
GROUPS = {"Creature.YouCtrl":"creatures you control", "Creature":"all creatures",
          "Creature.OppCtrl":"creatures your opponents control",
          "Creature.Other+YouCtrl":"other creatures you control"}
WORDS = "zero a two three four five six seven eight nine ten".split()
RECOVER = {
    "Card.YouOwn": "card", "Creature.YouOwn": "creature card",
    "Artifact.YouOwn": "artifact card", "Enchantment.YouOwn": "enchantment card",
    "Land.YouOwn": "land card", "Permanent.YouOwn": "permanent card",
    "Instant.YouOwn": "instant card", "Sorcery.YouOwn": "sorcery card",
    "Instant.YouOwn,Sorcery.YouOwn": "instant or sorcery card",
    "Artifact.YouOwn,Enchantment.YouOwn": "artifact or enchantment card",
    "Artifact.YouOwn,Creature.YouOwn": "artifact or creature card",
}
GRANTS = {"Flying","First Strike","Double Strike","Vigilance","Trample","Reach","Haste",
          "Lifelink","Deathtouch","Hexproof","Indestructible","Menace","Fear","Intimidate","Shroud"}


def normalize(text):
    return " ".join(re.sub(r" \([^()]*\)", "", text.replace("\\n", " ")).lower().split())


def step(op, args, target, first, name):
    if target.startswith("Seats:"):
        scope=target[6:]
        if not first or scope not in ("You","Player","Player.Opponent"):
            return
        key="NumDmg" if op=="DealDamage" else "LifeAmount" if op.endswith("Life") else "NumCards"
        n=args.pop(key,"")
        if not re.fullmatch("[1-9]|10",n):
            return
        subject={"You":"you","Player":"each player","Player.Opponent":"each opponent"}[scope]
        if op=="DealDamage":
            return [[op,int(n),0]], [f"{who} deals {n} damage to {subject}." for who in
                                      (name.lower(),"this creature","this artifact","this enchantment","it")]
        life=op.endswith("Life")
        count=n+" life" if life else WORDS[int(n)]+(" card" if n=="1" else " cards")
        verb=op.removesuffix("Life").lower()+("s" if scope!="You" else "")
        prefix="" if not life and scope=="You" else subject+" "
        return [[op,int(n),0]],[prefix+verb+" "+count+"."]
    if target in RECOVER:
        if (not first or op!="ChangeZone" or args.pop("Origin","")!="Graveyard"
                or args.pop("TgtZone","Graveyard")!="Graveyard" or args.pop("Destination","")!="Hand"):
            return
        return [["Recover",0,0]], [f"return target {RECOVER[target]} from your graveyard to your hand."]
    subject = TARGETS.get(target,"this creature") if first else "it"
    group=target.startswith("Group:")
    if group:
        subject=GROUPS[target[6:]]
    if target.endswith(",Planeswalker") and op!="DealDamage":
        return
    if first and target in ("Player","Opponent") and op in ("Mill","Draw","Discard","GainLife","LoseLife"):
        if op=="Discard" and args.pop("Mode","")!="TgtChoose":
            return
        life=op.endswith("Life")
        n=args.pop("LifeAmount" if life else "NumCards","")
        if not re.fullmatch("[1-9]|10",n):
            return
        count=n+" life" if life else WORDS[int(n)]+(" card" if n=="1" else " cards")
        verb=op.removesuffix("Life").lower()+"s"
        return [["Target"+op,int(n),0]], [f"{subject} {verb} {count}."]
    if target in ("Player","Opponent","Any") and first and op!="DealDamage":
        return
    if not first:
        who = args.pop("Defined", None)
        if op == "Draw" and who in (None,"You") and args.pop("NumCards","")=="1":
            return [["Draw",1,0]], ["draw a card."]
        if op in ("GainLife","LoseLife") and who in (None,"You"):
            n=args.pop("LifeAmount","")
            if re.fullmatch("[1-9]",n):
                return [[op,int(n),0]], ["you "+op[:-4].lower()+" "+n+" life."]
        if who!="Targeted":
            return
    if op in ("Tap","Untap","Destroy"):
        return [[op,0,0]], [op.lower()+" "+subject+"."]
    if op=="ChangeZone" and args.pop("Origin","")=="Battlefield":
        dest=args.pop("Destination","")
        if dest=="Hand":
            return [["Bounce",0,0]], ["return "+subject+" to its owner's hand."]
        if dest=="Exile":
            return [["Exile",0,0]], ["exile "+subject+"."]
        if dest=="Library" and args.pop("LibraryPosition","0")=="0":
            return [["Top",0,0]], ["put "+subject+" on top of its owner's library."]
    if op=="DealDamage" and (target.startswith("Creature") or target in ("Player","Opponent","Any") or target in TRIBAL or target.endswith(",Planeswalker")):
        n=args.pop("NumDmg","")
        if re.fullmatch("[1-9]",n):
            return [[op,int(n),0]], [x+" deals "+n+" damage to "+subject+"."
                                     for x in (name.lower(),"this creature","this artifact","this enchantment","it")]
    if op=="PutCounter" and (target.startswith("Creature") or target=="Self" or target in TRIBAL or group):
        if group:
            subject=subject.replace("all ","").replace("creatures","creature")
            subject="each "+subject
        sign={"P1P1":1,"M1M1":-1}.get(args.pop("CounterType",""))
        n=args.pop("CounterNum","")
        if sign and (sign>0 or not group) and re.fullmatch("[1-9]",n):
            count=WORDS[int(n)]
            kind="counter" if n=="1" else "counters"
            value=sign*int(n)
            return [[op,value,value]],[f"put {count} {sign:+}/{sign:+} {kind} on {subject}."]
    if op!="Pump" or not (target.startswith("Creature") or group or target=="Self" or target in TRIBAL):
        return
    delta = [args.pop(key,"0") for key in ("NumAtt","NumDef")]
    if not all(re.fullmatch(r"[+-]?(?:\d|1[01])",v) for v in delta):
        return
    a,b = map(int, delta)
    grants=args.pop("KW","").split(" & ") if "KW" in args else []
    if set(grants)-GRANTS or len(set(grants))!=len(grants) or len(grants)>2:
        return
    ops,parts=[],[]
    if a or b:
        ops.append(["Pump",a,b])
        parts.append(f"gets {a:+}/{b:+}")
    if grants:
        ops.extend([k,0,0] for k in grants)
        parts.append("gains "+" and ".join(grants).lower())
    if not ops:
        return
    clause=subject+" "+" and ".join(parts)
    if group:
        clause=clause.replace(" gets "," get ").replace(" gains "," gain ")
    return ops, [clause+" until end of turn.", "until end of turn, "+clause+"."]


def profile(script):
    import range_spells, project_effect, dig_wave, review165, single166, pairs167, pairs168, scenarios171
    import land_mana, spell_land, land_wave, combat_window, repeat_token, casting_variants, limited_windows
    if "AlternateMode:Modal\n" in script:
        return spell_land.profile(script)
    return (targeted(script) or permanent_chain.profile(script) or batch76.profile(script)
            or batch78.profile(script) or batch79.profile(script) or batch81.profile(script)
            or batch82.profile(script) or batch83.profile(script)
            or mechanism_reuse.profile(script) or complex_mana.profile(script) or events99.profile(script) or upkeep100.profile(script) or alternatives101.profile(script) or skills102.profile(script) or actions103.profile(script) or mix104.profile(script) or branches105.profile(script) or land_mana.profile(script) or land_wave.profile(script) or combat_window.profile(script) or repeat_token.profile(script) or casting_variants.cycling(script) or limited_windows.profile(script) or combat_batch.profile(script) or range_spells.profile(script) or project_effect.profile(script)
            or yard_profile(script) or dig_wave.profile(script) or review165.profile(script) or single166.profile(script) or pairs167.profile(script) or pairs168.profile(script) or scenarios171.profile(script))


def yard_profile(script):
    if "Origin$ Graveyard" not in script or "ValidTgts$ " not in script:
        return
    spec=targeted(script, yard=True)
    if spec and spec["target"].startswith("Yard:") and not spec.get("payment"):
        return spec


def targeted(script, normal_text=None, yard=False):
    lines=script.strip().splitlines()
    if (len(lines)<5 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*",lines[1])):
        return
    name=lines[0][5:]
    oracle=lines[-1][7:]
    creature=bool(re.fullmatch(r"Types:(?:Legendary )?(?:Artifact |Enchantment )?Creature [\w -]+",lines[2]))
    keys=[]
    rest=lines[4 if creature else 3:-1]
    prefix=""
    optional=False
    death=False
    payment=None
    sorcery=False
    permanent=creature or lines[2] in ("Types:Artifact","Types:Enchantment")
    if creature:
        if not re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]):
            return
        while rest and rest[0].startswith("K:"):
            keys.append(rest.pop(0)[2:])
        if set(keys)-KEYS or len(keys)!=len(set(keys)):
            return
    activation=(creature or lines[2] in ("Types:Artifact","Types:Enchantment")) and len(rest)==1 and rest[0].startswith("A:AB$ ")
    if activation:
        current=rest.pop(0)[6:]
        printed=oracle.split("\\n")[-1]
        base=normalize(oracle[:-len(printed)].replace("\\n",","))
        if sorted(x.strip() for x in base.split(",") if x.strip())!=sorted(k.lower() for k in keys):
            return
    elif permanent and len(rest)>=2 and (yard or not lines[2].startswith("Types:Legendary ")):
        head=rest.pop(0)
        if not head.startswith("T:"):
            return
        trigger=fields(head[2:])
        ref=trigger.pop("Execute","")
        printed=trigger.pop("TriggerDescription","")
        optional=trigger.get("OptionalDecider")=="You"
        if optional:
            trigger.pop("OptionalDecider")
        death=creature and trigger==dict(Mode="ChangesZone",Origin="Battlefield",Destination="Graveyard",ValidCard="Card.Self")
        if (not ref or not printed or not oracle.endswith(printed)
                or trigger.pop("TriggerZones","Battlefield")!="Battlefield"
                or not death and trigger!=dict(Mode="ChangesZone",Origin="Any",Destination="Battlefield",ValidCard="Card.Self")):
            return
        base=normalize(oracle[:-len(printed)].replace("\\n",","))
        if sorted(x.strip() for x in base.split(",") if x.strip())!=sorted(k.lower() for k in keys):
            return
        prefix="when this "+("creature" if creature else lines[2][6:].lower())+" enters, "+("you may " if optional else "")
        if death:
            prefix="when this creature dies, "+("you may " if optional else "")
        current=None
    elif re.fullmatch(r"Types:(?:Kindred )?(?:Instant|Sorcery)(?: [A-Za-z]+)?",lines[2]) and rest and rest[0].startswith("A:SP$ "):
        current=rest.pop(0)[6:]
        ref=None
        printed=oracle
    else:
        return
    helpers={}
    for line in rest:
        m=re.fullmatch(r"SVar:(\w+):DB\$ (.+)",line)
        if not m or m[1] in helpers:
            return
        helpers[m[1]]=m[2]
    if permanent and not activation:
        current=helpers.pop(ref,None)
    ops=[]
    phrases=[""]
    descriptions=[]
    while current:
        op,sep,raw=current.partition(" | ")
        args=fields(raw)
        if not sep or not args:
            return
        if activation:
            if args.get("SorcerySpeed")=="True":
                sorcery=True
                args.pop("SorcerySpeed")
            raw_cost=args.pop("Cost","")
            raw_cost,payment=split_sacrifice(raw_cost)
            if payment and payment not in ("Sac<1/Artifact>","Sac<1/Land>","Sac<1/Creature>",
                    "Sac<1/Permanent>","Sac<1/Creature.Other/another creature>",
                    "Sac<1/Artifact;Creature/artifact or creature>","Sac<1/Permanent.nonLand/nonland permanent>"):
                return
            if m:=re.search(r"(?:^| )(Discard<1/Card>|PayLife<[1-9]>)$",raw_cost):
                if payment:
                    return
                raw_cost,payment=raw_cost[:m.start()],m[1]
            sacrifice=raw_cost=="Sac<1/CARDNAME>" or raw_cost.endswith(" Sac<1/CARDNAME>")
            if sacrifice:
                raw_cost=raw_cost.removesuffix("Sac<1/CARDNAME>").removesuffix(" ")
            if op not in ("Tap","Untap","Pump","ChangeZone","Destroy","PutCounter","PumpAll","PutCounterAll",
                          "DealDamage","GainLife","LoseLife","Mill","Draw","Discard"):
                return
            if not ((payment or sacrifice) and not raw_cost) and not re.fullmatch(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*(?: T)?|T",raw_cost):
                return
            cost="".join("{"+x+"}" for x in raw_cost.split()).replace("}{T}","}, {T}")
            prefix=cost.lower()
            if sacrifice:
                subject="creature" if creature else lines[2][6:].lower()
                prefix+=(", " if prefix else "")+"sacrifice this "+subject
                cost+=("，" if cost else "")+"牺牲此"+{"creature":"生物","artifact":"神器","enchantment":"结界"}[subject]
            if payment:
                if sacrifice:
                    return
                if payment.startswith("Sac"):
                    en,cn=SAC_CHOICES[payment]
                    en,cn="sacrifice "+en,"牺牲"+cn
                elif payment.startswith("PayLife"):
                    en,cn=f"pay {payment[8]} life",f"支付{payment[8]}点生命"
                else:
                    en,cn="discard a card","弃一张牌"
                prefix+=(", " if prefix else "")+en
                cost+=("，" if cost else "")+cn
            prefix+=": "
        if not ops:
            target=args.pop("ValidTgts","")
            if not target and op in ("PumpAll","PutCounterAll") and not optional:
                scope=args.pop("ValidCards","").replace("Creature.YouCtrl+Other","Creature.Other+YouCtrl")
                if scope not in GROUPS:
                    return
                target="Group:"+scope
                op=op.removesuffix("All")
            # Self ChangeZone erroneously follows a destroyed source to its new zone at b49fb2d.
            elif not target and activation and creature and op in ("Pump","PutCounter") and args.get("Defined","Self")=="Self" and not sacrifice:
                target=args.pop("Defined","Self")
            elif not target and not optional and op in ("GainLife","LoseLife","Draw","Mill","DealDamage"):
                target="Seats:"+args.pop("Defined","You" if op in ("Draw","GainLife") else "")
            elif yard and target and op=="ChangeZone" and args.get("Origin")=="Graveyard":
                target="Yard:"+target
            elif (target not in TARGETS and target not in RECOVER) or (not creature and "Other" in target) or payment and target in RECOVER:
                return
            args.pop("TgtPrompt",None)
        desc=args.pop("SpellDescription","")
        if desc:
            descriptions.append(normalize(desc))
        if args.pop("IsCurse","True")!="True":
            return
        ref=args.pop("SubAbility","")
        if yard:
            from yard_wave import parse
            if ops or ref or op!="ChangeZone" or not target.startswith("Yard:"):
                return
            result=parse(args,target[5:])
        else:
            result=step(op,args,target,not ops,name)
        if args or not result or (ref and (ref not in helpers or target=="Self" or target.startswith("Group:"))):
            return
        effects,options=result
        phrases=[(p+" "+q).strip() for p in phrases for q in options]
        ops.extend(effects)
        current=helpers.pop(ref) if ref else None
    if not ops or helpers:
        return
    expected=normalize(printed).replace("-0/","+0/").replace("/-0","/+0")
    if permanent and not activation:
        expected=expected.split(" — ")[-1]
        if yard and creature:
            for noun in [name,name.split(",")[0],name.split(" the ")[0]]:
                expected=expected.replace("when "+noun.lower()+" enters,","when this creature enters,")
    def wording(text):
        text=text.replace("-0/","+0/").replace("/-0","/+0")
        if target in TRIBAL:
            noun=TRIBAL[target].lower()
            text=text.replace("target "+noun+" creature", "target "+noun)
        if creature and activation:
            for subject in (name.lower(),name.lower().split(",")[0]):
                text=text.replace(subject+" deals ", "this creature deals ")
                text=text.replace(subject+" gets ", "this creature gets ")
                text=text.replace("counter on "+subject+".", "counter on this creature.")
                text=text.replace("sacrifice "+subject+":", "sacrifice this creature:")
        if group_scope:
            text=text.replace("each creature you control gets ","creatures you control get ")
        return text
    group_scope=target=="Group:Creature.YouCtrl"
    alternatives=set()
    for phrase in phrases:
        full=prefix+phrase+(" activate only as a sorcery." if sorcery else "")
        alternatives.add(full)
        if optional:
            for verb in ("deals","gets","loses","discards","gains"):
                alternatives.add(full.replace("you may ","you may have ").replace(" "+verb+" "," "+verb[:-1]+" "))
        if len(ops)>1:
            alternatives.add(full.replace(". you gain "," and you gain ").replace(". draw "," and you draw "))
            for verb in ("tap","untap"):
                alternatives.add(full.replace(". "+verb+" it.",". "+verb+" that creature."))
                alternatives.add(full.replace(". "+verb+" it."," and "+verb+" it."))
    if wording(expected) not in {wording(a) for a in alternatives}:
        return
    if (activation or not permanent) and not descriptions:
        return
    if any(wording(d.replace("cardname","this creature" if creature else name.lower())) not in wording(expected) for d in descriptions):
        return
    if death and (target in RECOVER or target in COMBAT_TARGETS or target.startswith("Seats:")):
        return
    rule=localized().get(name,"") if normal_text is None else normal_text
    if yard:
        rule=rule.removesuffix(r"\n")
    if permanent:
        rule=rule.split("\\n")[-1]
    if activation:
        label,sep,rule=rule.partition("：")
        if not sep or label.replace("，",",").replace(" ","")!=cost.replace("，",",").replace(" ",""):
            return
    rule=rule.replace("\\n","")
    if not re.search(r"[\u4e00-\u9fff]",rule) or re.search("[a-zA-Z]{3,}",rule):
        return
    return dict(kind="Modular",event="target_activate" if activation else "target_death" if death else "target_enter" if permanent else "target_spell",
                **({"payment":payment} if payment else {}),
                **({"sorcery":True} if sorcery else {}),
                **({"tribe":TRIBAL[target]} if target in TRIBAL else {}),
                **({"cost":cost} if activation else {}),
                **({"optional":True} if optional else {}),
                **({"sacrifice":True} if activation and sacrifice else {}),
                target=target,ops=ops,keys=sorted(keys),trigger=rule,
                lines=lines[1:4 if creature else 3],creature=creature)
