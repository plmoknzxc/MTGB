"""Closed combinations of one event and a linear chain of fixed effects."""
from functools import lru_cache
from pathlib import Path
import re

from evasion import COMBAT_KEYWORDS

ASSETS = Path(__file__).resolve().parents[2] / "Assets/StreamingAssets/CardTranslations"
KEYS = COMBAT_KEYWORDS | {"Menace", "Hexproof", "Shroud", "Fear", "Intimidate", "Horsemanship"}
AMOUNTS = {"Draw":"NumCards", "GainLife":"LifeAmount", "LoseLife":"LifeAmount",
           "Mill":"NumCards", "DealDamage":"NumDmg"}
EVENTS = {
    "Attacks": ("attack", "attacks"),
    "AttackerBlocked": ("blocked", "becomes blocked"),
    "Blocks": ("blocks", "blocks"),
    "Taps": ("taps", "becomes tapped"),
}
BODIES = {"Card.Self":"self", "Creature.Other":"other", "Creature.Other+YouCtrl":"ally",
          "Creature.YouCtrl":"mine", "Creature.OppCtrl":"enemy", "Creature":"any", "Land.YouCtrl":"land"}

# Read intended timing, recipient and quantities from Oracle separately from SA's
# Execute/SubAbility chain. A supported action inside a different rule must not pass.
TIMING = {
    "when this creature enters":"enter_self", "when this creature dies":"dies_self",
    "whenever this creature attacks":"attack", "whenever this creature blocks":"blocks",
    "whenever this creature becomes blocked":"blocked", "whenever this creature becomes tapped":"taps",
    "at the beginning of your upkeep":"upkeep", "whenever you gain life":"gain",
    "whenever a land you control enters":"enter_land",
    "whenever this creature or another creature you control enters":"enter_mine",
}
for subject, scope in (("a creature","any"), ("another creature","other"),
                       ("a creature you control","mine"), ("another creature you control","ally"),
                       ("a creature an opponent controls","enemy")):
    TIMING[f"whenever {subject} enters"]="enter_"+scope
    TIMING[f"whenever {subject} dies"]="dies_"+scope
for subject, scope in (("a","all"), ("a noncreature","noncreature"), ("a creature","creature"),
                       ("an instant or sorcery","spell"), ("an artifact","artifact"),
                       ("an enchantment","enchantment")):
    TIMING[f"whenever you cast {subject} spell"]="cast_"+scope


def printed_effects(name, rule, event):
    text = re.sub(r" \([^()]*\)", "", rule).lower().removesuffix(".")
    if event != "spell":
        when, sep, text = text.split(" — ")[-1].partition(", ")
        when = when.replace(name.lower().split(",")[0], "this creature") if "," in name else when
        if not sep or TIMING.get(when)!=event:
            return
    text = text.replace(name.lower()+" deals ", "this creature deals ")
    effects=[]
    recipient="you"
    for part in re.split(r"\. |, (?:then )?| and ",text):
        if m:=re.fullmatch(r"(?:it|this creature) gets ([+-]\d)/([+-]\d) until end of turn",part):
            effects.append(["Pump",int(m[1]),int(m[2])])
            continue
        if part in ("put a +1/+1 counter on this creature","put a +1/+1 counter on "+name.lower().split(",")[0]):
            effects.append(["PutCounter",1,1])
            continue
        if m:=re.fullmatch(r"(.+) deals (\d+) damage to (.+)",part):
            if m[1] not in ("this creature","it","he",name.lower()):
                return
            op, amount, recipient="DealDamage",int(m[2]),m[3]
        else:
            m=re.fullmatch(r"(?:(you|each player|each opponent|defending player) )?(.+)",part)
            if not m:
                return
            recipient=m[1] or recipient
            if life:=re.fullmatch(r"(gain|lose)s? (\d+) life",m[2]):
                op,amount=("GainLife" if life[1]=="gain" else "LoseLife"),int(life[2])
            elif cards:=re.fullmatch(r"(draw|mill)s? (\w+) cards?",m[2]):
                words="zero a two three four five six seven eight nine ten".split()
                if cards[2] not in words:
                    return
                op,amount=("Draw" if cards[1]=="draw" else "Mill"),words.index(cards[2])
            else:
                return
        if recipient not in ("you","each player","each opponent","defending player"):
            return
        effects.append([op,amount if recipient in ("each player","you") else 0,
                        0 if recipient=="you" else amount])
    return effects


@lru_cache(maxsize=1)
def localized():
    rules = {}
    for file in ("zh-CN.txt", "zh-CN.supplement.txt"):
        for line in (ASSETS/file).read_text(encoding="utf-8-sig").splitlines():
            parts = line.split("|")
            if len(parts) >= 4 and parts[3]:
                rules.setdefault(parts[0],parts[3])
    from mosaic_profiles import EXTRA
    import eclipse_profiles
    extra = EXTRA | eclipse_profiles.EXTRA
    for line in (ASSETS / "zh-CN.review.txt").read_text(encoding="utf-8-sig").splitlines():
        parts = line.split("|")
        if len(parts) >= 4 and parts[0] in extra and parts[3]:
            rules.setdefault(parts[0], parts[3])
    return rules


def fields(raw):
    pairs = [x.partition("$ ") for x in raw.split(" | ")]
    result = {k:v for k,sep,v in pairs if sep and v}
    return result if len(result)==len(pairs) else {}


def event_type(props, oracle):
    event = props.pop("Mode",None)
    if props.pop("TriggerZones","Battlefield") != "Battlefield":
        return
    card = props.pop("ValidCard","")
    if event == "ChangesZone":
        zone = props.pop("Origin",""), props.pop("Destination","")
        if card not in BODIES:
            return
        if zone == ("Any","Battlefield") and " enters" in oracle:
            return "enter_"+BODIES[card]
        if zone == ("Battlefield","Graveyard") and " dies" in oracle and card!="Land.YouCtrl":
            return "dies_"+BODIES[card]
    elif event in EVENTS and card=="Card.Self" and EVENTS[event][1] in oracle:
        return EVENTS[event][0]
    elif event == "Phase" and not card and props.pop("Phase","")=="Upkeep":
        if props.pop("ValidPlayer","")=="You" and "your upkeep" in oracle:
            return "upkeep"
    elif event == "LifeGained" and not card and props.pop("ValidPlayer","")=="You" and "you gain life" in oracle:
        return "gain"
    elif event=="SpellCast" and props.pop("ValidActivatingPlayer","")=="You" and "you cast" in oracle:
        return {"Card.nonCreature":"cast_noncreature","Instant,Sorcery":"cast_spell",
                "Enchantment":"cast_enchantment","Creature":"cast_creature","Artifact":"cast_artifact",
                "Card":"cast_all"}.get(card)


def effect(op, args, event):
    target = args.pop("Defined", "You")
    if op == "Pump" and target=="Self":
        a,b = args.pop("NumAtt","0"),args.pop("NumDef","0")
        if all(re.fullmatch(r"[+-]?[0-9]",x) for x in (a,b)) and (int(a) or int(b)):
            return [op, int(a), int(b)]
    if op=="PutCounter" and target=="Self" and args.pop("CounterType","")=="P1P1":
        n = args.pop("CounterNum","")
        if re.fullmatch("[1-9]",n):
            return [op,int(n),int(n)]
    if op not in AMOUNTS:
        return
    n = args.pop(AMOUNTS[op],"")
    if not re.fullmatch("[1-9]|10",n):
        return
    if target == "TriggeredDefendingPlayer" and event=="attack":
        target = "Player.Opponent"
    if target not in ("You","Player.Opponent","Player"):
        return
    return [op,int(n) if target!="Player.Opponent" else 0,int(n) if target!="You" else 0]


def profile(script):
    import flashback_spells, token_events, search_wave
    if matched := search_wave.profile(script) or flashback_spells.profile(script) or token_events.profile(script):
        return matched
    lines=script.strip().splitlines()
    if (len(lines)<5 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*",lines[1])):
        return
    name=lines[0][5:]
    oracle=lines[-1][7:]
    creature=bool(re.fullmatch(r"Types:(?:Legendary )?(?:Artifact |Enchantment )?Creature [\w -]+",lines[2]))
    if creature:
        if not re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3]):
            return
    elif lines[2] not in ("Types:Artifact","Types:Enchantment","Types:Instant","Types:Sorcery"):
        return
    rest=lines[4 if creature else 3:-1]
    keys=[]
    while rest and rest[0].startswith("K:"):
        keys.append(rest.pop(0)[2:])
    if not rest or set(keys)-KEYS or len(keys)!=len(set(keys)) or (keys and not creature):
        return
    head=rest.pop(0)
    chain={}
    for line in rest:
        match=re.fullmatch(r"SVar:(\w+):DB\$ (.+)",line)
        if not match or match[1] in chain:
            return
        chain[match[1]]=match[2]
    if head.startswith("T:") and lines[2] not in ("Types:Instant","Types:Sorcery"):
        props=fields(head[2:])
        desc=props.pop("TriggerDescription","")
        ref=props.pop("Execute","")
        if not desc or not oracle.endswith(desc) or ref not in chain:
            return
        printed=re.sub(r" \([^()]*\)","",oracle[:-len(desc)]).replace("\\n",",")
        if sorted(x.strip().lower() for x in printed.split(",") if x.strip()) != sorted(k.lower() for k in keys):
            return
        event=event_type(props,desc)
        if props or not event:
            return
        current=chain.pop(ref)
    elif head.startswith("A:SP$ ") and lines[2] in ("Types:Instant","Types:Sorcery"):
        event="spell"
        current,sep,desc=head[6:].partition(" | SpellDescription$ ")
        if not sep or desc!=oracle:
            return
    else:
        return
    ops=[]
    while current:
        op,sep,raw=current.partition(" | ")
        args=fields(raw)
        if not sep or not args:
            return
        ref=args.pop("SubAbility","")
        item=effect(op,args,event)
        if not item or args or (ref and ref not in chain):
            return
        if op in ("Pump","PutCounter") and (not creature or event=="dies_self"):
            return
        ops.append(item)
        current=chain.pop(ref) if ref else ""
    if chain or not ops or (event=="gain" and any(op[0]=="GainLife" for op in ops)):
        return
    if printed_effects(name, desc, event)!=ops:
        return
    # The stack description comes from MTGB's localized data, never from a raw SA line.
    rule=localized().get(name,"").split("\\n")[-1]
    if not re.search(r"[\u4e00-\u9fff]",rule) or re.search("[a-zA-Z]{3,}",rule):
        return
    return dict(kind="Modular",event=event,ops=ops,keys=sorted(keys),trigger=rule,
                lines=lines[1:4 if creature else 3], creature=creature)
