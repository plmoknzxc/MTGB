"""Closed land profiles. Match the entire land, not just its first mana row."""
import re

# script suffix -> cost/effect fixture, printed text, player-facing constraint
LIMITS = {
    "RestrictValid$ Spell.Creature": ("creature", "Spend this mana only to cast a creature spell.", "仅限施放生物咒语"),
    "RestrictValid$ Spell.Artifact": ("artifact", "Spend this mana only to cast artifact spells.", "仅限施放神器咒语"),
    "RestrictValid$ Spell.MultiColor": ("multi", "Spend this mana only to cast a multicolored spell.", "仅限施放多色咒语"),
    "RestrictValid$ Spell.Knight,Spell.Equipment": ("knight", "Spend this mana only to cast a Knight or Equipment spell.", "仅限施放骑士或武具咒语"),
    "RestrictValid$ Spell.Lesson,Spell.Shrine": ("lessonLand", "Spend this mana only to cast a Lesson or Shrine spell.", "仅限施放课程或祭祠咒语"),
    "IsPresent$ Card.Self+ThisTurnEntered_Battlefield,Land.Basic+YouCtrl": ("early", "Activate only if this land entered this turn or if you control a basic land.", ""),
    "IsPresent$ Artifact.YouCtrl": ("industry","Activate only if you control an artifact.",""),
}
LIMITS["IsPresent$ Land.Basic+YouCtrl,Card.Self+ThisTurnEntered_Battlefield"] = LIMITS["IsPresent$ Card.Self+ThisTurnEntered_Battlefield,Land.Basic+YouCtrl"]
for land, article in (("Island","an"),("Swamp","a"),("Plains","a")):
    LIMITS[f"IsPresent$ {land}.YouCtrl"] = (land, f"Activate only if you control {article} {land}.", "")

def symbols(seq):
    return "".join("{"+x+"}" for x in seq)

# Match the complete cost, restriction, ability text and printed text together.
# A use-restricted colour is a separate operation even when the colour matches.
SPECIAL = {}

def special(cost, production, rule, price, op, out, fuel, label):
    line = f"A:AB$ Mana | Cost$ {cost} | Produced$ {production} | SpellDescription$ {rule}"
    SPECIAL[line] = ([out, fuel, op, label], price + ": " + rule)

special("T PayLife<1>", "Any | RestrictValid$ Spell.withDevoid",
        "Add one mana of any color. Spend this mana only to cast a spell with devoid.",
        "{T}, Pay 1 life", "devoid", "*", 0, "{T}，支付1点生命（仅限施放虚色咒语）")
special("T", "C | Amount$ 2 | RestrictValid$ Spell.Colorless+Eldrazi,Activated.Colorless+Eldrazi",
        "Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells or activate abilities of colorless Eldrazi.",
        "{T}", "eldrazi", "CC", 0, "{T}（仅限无色奥札奇咒语或无色奥札奇的启动式异能）")
special("T", "Any | RestrictValid$ Spell.Cleric,Spell.Rogue,Spell.Warrior,Spell.Wizard,Activated.Cleric,Activated.Rogue,Activated.Warrior,Activated.Wizard",
        "Add one mana of any color. Spend this mana only to cast a Cleric, Rogue, Warrior, or Wizard spell or to activate an ability of a Cleric, Rogue, Warrior, or Wizard.",
        "{T}", "party", "*", 0, "{T}（仅限僧侣、浪客、战士或法术师的咒语或启动式异能）")
special("T", "C | Amount$ 2 | RestrictValid$ Spell.Colorless | IsPresent$ Land.YouCtrl | PresentCompare$ GE7",
        "Add {C}{C}. Spend this mana only to cast colorless spells. Activate only if you control seven or more lands.",
        "{T}", "seven", "CC", 0, "{T}（仅限施放无色咒语）")
special("2 G G T", "G | Amount$ 6 | RestrictValid$ Spell.Creature,Activated.Creature",
        "Add six {G}. Spend this mana only to cast creature spells or activate abilities of creatures.",
        "{2}{G}{G}, {T}", "castle", "GGGGGG", 4, "{2}{G}{G}，{T}（仅限生物咒语或生物的启动式异能）")
special("T PayLife<2>", "C | Amount$ 2 | RestrictValid$ Spell.Legendary",
        "Add {C}{C}. Spend this mana only to cast legendary spells.",
        "{T}, Pay 2 life", "legendLife", "CC", 0, "{T}，支付2点生命（仅限施放传奇咒语）")
special("1 T", "Combo Any | Amount$ 2 | RestrictValid$ Spell.Legendary",
        "Add two mana in any combination of colors. Spend this mana only to cast legendary spells.",
        "{1}, {T}", "legendPair", "*2", 1, "{1}，{T}（仅限施放传奇咒语）")
special("T SubCounter<1/CHARGE>", "Any", "Add one mana of any color.",
        "{T}, Remove a charge counter from this land", "charge", "*", 0, "{T}，移去一个充电指示物")

def mode(line):
    if line in SPECIAL:
        return SPECIAL[line]
    m = re.fullmatch(r"A:AB\$ Mana \| Cost\$ ([^|]+) \| Produced\$ ((?:Combo )?[WUBRGC](?: [WUBRGC])*|Any)(?: \| Amount\$ ([23]))?(?: \| ([^|]+))? \| SpellDescription\$ (.+)", line)
    if not m:
        return
    cost, raw, amount, condition, text = m.groups()
    op, fuel, price, label = "tap", 0, "{T}", "{T}"
    if re.fullmatch(r"[WUBRG]{2} T",cost):
        cost=cost[0]+"/"+cost[1:]
    if cost == "T Sac<1/CARDNAME>":
        op, price, label = "self", "{T}, Sacrifice this land", "{T}，牺牲此地"
    elif cost in ("T tapXType<1/Creature>", "T tapXType<1/Creature.untapped/untapped creature you control>"):
        op, price, label = "assist", "{T}, Tap an untapped creature you control", "{T}，横置一个未横置的己方生物"
    elif cost == "T Sac<1/Creature>":
        op, price, label = "sacrifice", "{T}, Sacrifice a creature", "{T}，牺牲一个生物"
    elif cost == "T PayLife<1>":
        op, price, label = "life", "{T}, Pay 1 life", "{T}，支付1点生命"
    elif re.fullmatch(r"[125] T",cost):
        op, fuel = "filter", int(cost[0])
        price = symbols(cost[0]) + ", {T}"
        label = symbols(cost[0]) + "，{T}"
    elif re.fullmatch(r"[WUBRG]/[WUBRG] T", cost):
        op, fuel = "hybrid", 1
        price = "{"+cost[:3]+"}, {T}"
        label = "{"+cost[:3]+"}，{T}"
    elif cost != "T":
        return
    colors = raw.removeprefix("Combo ").replace(" ","")
    if raw == "Any" and not amount:
        out, rule = "*", "one mana of any color"
    elif raw.startswith("Combo ") and len(colors)==len(set(colors)) and len(colors) in (2,3):
        if op=="hybrid":
            if amount!="2" or colors!=cost[0]+cost[2]:
                return
            x,y=colors
            out=x+x+"/"+x+y+"/"+y+y
        elif not amount:
            out="/".join(colors)
        else:
            return
        parts=list(map(symbols,out.split("/")))
        rule=" or ".join(parts) if len(parts)==2 else ", ".join(parts[:-1])+", or "+parts[-1]
    elif re.fullmatch("[WUBRGC]+",colors) and op!="hybrid":
        out=colors*int(amount or 1)
        rule=symbols(out)
    else:
        return
    desc="Add "+rule+"."
    if condition:
        if condition not in LIMITS or op not in ("tap","life"):
            return
        op, extra, note=LIMITS[condition]
        if (cost=="T PayLife<1>") != (op=="industry"):
            return
        desc+=" "+extra
        if note:
            label+="（"+note+"）"
    if text!=desc or op=="life":
        return
    return [out,fuel,op,label],price+": "+desc

def normalize(script):
    # Two filters spell out all three options as separate rows. Only fold
    # exact equivalent triplets into the same Combo form as the other eight.
    lines=script.strip().splitlines()
    if len(lines)!=8 or lines[2]!="Types:Land":
        return script
    m=re.match(r"A:AB\$ Mana \| Cost\$ ([WUBRG])([WUBRG]) T \|",lines[4])
    if not m or m[1]==m[2]:
        return script
    x,y=m.groups()
    desc=f"Add {symbols(x+x)}, {symbols(x+y)}, or {symbols(y+y)}."
    prefix=f"A:AB$ Mana | Cost$ {x}{y} T | Produced$ "
    for i,(a,b) in enumerate(((x,x),(x,y),(y,y)),4):
        pair=f"{a} {b}"
        if lines[i] not in {prefix+pair+" | SpellDescription$ "+desc,
                            prefix+(pair if a!=b else a+" | Amount$ 2")+" | SpellDescription$ Add "+symbols(a+b)+"."}:
            return script
    lines[4:7]=[prefix+f"Combo {x} {y} | Amount$ 2 | SpellDescription$ "+desc]
    return "\n".join(lines)

def profile(script):
    lines=normalize(script).strip().splitlines()
    if len(lines)==6 and lines[2] in ("Types:Land Island Swamp","Types:Land Swamp Mountain","Types:Land Plains Island"):
        colors=[dict(Plains="W",Island="U",Swamp="B",Mountain="R")[t] for t in lines[2].split()[1:]]
        rule="This land enters tapped unless your opponents control eight or more lands."
        if lines[1]=="ManaCost:no cost" and lines[3:]==[
            "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ LandTapped | ReplacementResult$ Updated | Description$ "+rule,
            "SVar:LandTapped:DB$ Tap | Defined$ Self | ETB$ True | ConditionPresent$ Land.OppCtrl | ConditionCompare$ LT8",
            "Oracle:({T}: Add "+" or ".join(map(symbols,colors))+r".)\n"+rule]:
            return dict(kind="Modular",event="land_mana",target="threshold",creature=False,
                        lines=lines[1:3],trigger="",keys=[],modes=[[c,0,"tap","{T}"] for c in colors],
                        ops=[[c,0,1] for c in colors],cost="tap,tap",triggerTexts={"0":"{T}","1":"{T}"})
    if len(lines)<5 or lines[1]!="ManaCost:no cost" or lines[2] not in {
        "Types:Land","Types:Legendary Land","Types:Land Desert","Types:Artifact Land","Types:Land Town","Types:Enchantment Land"
    } or not lines[-1].startswith("Oracle:"):
        return
    body=lines[3:-1]
    rules=lines[-1][7:].replace(" ({C} represents colorless mana.)","").split(r"\n")
    entry="normal"
    if len(body) >= 3 and body[:2] == [
        "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ ETBCounters | ReplacementResult$ Updated | Description$ This land enters with a charge counter on it.",
        "SVar:ETBCounters:DB$ PutCounter | Defined$ Self | CounterType$ CHARGE | CounterNum$ 1 | ETB$ True"
    ] and rules[0] == "This land enters with a charge counter on it.":
        entry = "charged"
        body = body[2:]
        rules.pop(0)
    elif len(body) >= 3 and body[:2] == [
        "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ ETBTapped | ReplacementResult$ Updated | Description$ Taiga Stadium enters tapped unless you control a white, blue, or black permanent.",
        "SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True | ConditionPresent$ Permanent.White+YouCtrl,Permanent.Blue+YouCtrl,Permanent.Black+YouCtrl | ConditionCompare$ EQ0"
    ] and rules[0] == "Taiga Stadium enters tapped unless you control a white, blue, or black permanent.":
        entry = "stadium"
        body = body[2:]
        rules.pop(0)
    elif body[0].startswith("R:"):
        if len(body) >= 2 and "ReplaceWith$ LandTapped" in body[0]:
            body[0]=body[0].replace("ReplaceWith$ LandTapped","ReplaceWith$ ETBTapped")
            body[1]=body[1].replace("SVar:LandTapped:","SVar:ETBTapped:")
        if len(body)<3 or body[1]!="SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True":
            return
        head=rules.pop(0)
        fields=body[0].split(" | ")
        expected=["R:Event$ Moved","ValidCard$ Card.Self","Destination$ Battlefield","ReplacementResult$ Updated","ReplaceWith$ ETBTapped","Description$ "+head]
        if head=="This land enters tapped unless you control a Forest.":
            expected.extend(["IsPresent$ Forest.YouCtrl","PresentCompare$ EQ0"])
            entry="forest"
        elif head=="Untaidake enters tapped." and lines[0]=="Name:Untaidake, the Cloud Keeper":
            expected[-1]="Description$ CARDNAME enters tapped."
            entry="tapped"
        elif head=="This land enters tapped unless you have two or more opponents.":
            expected.extend(["IsPresent$ Player.Opponent","PresentCompare$ LT2"])
            entry="duel"
        elif head in ("This land enters tapped.",lines[0][5:]+" enters tapped."):
            entry="tapped"
        else:
            return
        if sorted(fields)!=sorted(expected):
            return
        body=body[2:]
    if lines[2]=="Types:Artifact Land" and body[0]=="K:Indestructible" and rules[:1]==["Indestructible"]:
        if entry not in ("normal","tapped"):
            return
        entry="bridge" if entry=="tapped" else "citadel"
        body=body[1:]
        rules.pop(0)
    if lines[2]=="Types:Legendary Land" and lines[0]!="Name:Untaidake, the Cloud Keeper" and (len(body)!=2 or "Sac<1/Creature>" not in body[1]):
        return
    if not 1<=len(body)<=3 or len(body)!=len(rules):
        return
    modes=[]
    for line,rule in zip(body,rules):
        item=mode(line.removesuffix(" ({C} represents colorless mana.)"))
        if not item or item[1]!=rule:
            return
        modes.append(item[0])
    if (entry=="charged") != any(m[2]=="charge" for m in modes):
        return
    if len({(m[0],m[3]) for m in modes})!=len(modes):
        return
    return dict(kind="Modular",event="land_mana",target=entry,creature=False,
                lines=lines[1:3],trigger="",keys=[],modes=modes,
                ops=[[out,fuel,1] for out,fuel,_,_ in modes],
                cost=",".join(m[2] for m in modes),
                triggerTexts={str(i):m[3] for i,m in enumerate(modes)})
