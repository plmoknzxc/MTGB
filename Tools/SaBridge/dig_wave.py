"""Closed rules for top-of-library selection. Reconstruct Oracle independently of SA defaults."""
import re
from modular import localized

NOUN = {
    "Artifact":"an artifact", "Creature":"a creature", "Land":"a land",
    "Card.Green":"a green", "Card.Human":"a human", "Card.Colorless":"a colorless",
    "Card.Historic":"a historic", "Creature,Land":"a creature or land",
    "Artifact,Creature,Land":"an artifact, creature, or land", "Dinosaur,Land":"a dinosaur or land",
    "Enchantment,Land":"an enchantment or land", "Instant,Sorcery":"an instant or sorcery",
    "Creature,Enchantment":"a creature or enchantment", "Artifact,Enchantment":"an artifact or enchantment",
    "Artifact,Pirate":"an artifact or pirate", "Card.nonCreature+nonLand":"a noncreature, nonland",
    "Goblin,Swamp,Mountain":"a goblin, swamp, or mountain", "Elf,Swamp,Forest":"an elf, swamp, or forest",
    "Elemental,Island,Mountain":"an elemental, island, or mountain",
    "Kithkin,Forest,Plains":"a kithkin, forest, or plains", "Merfolk,Plains,Island":"a merfolk, plains, or island",
    "Card.Mutant,Card.Ninja,Card.Turtle,Card.Land":"a mutant, ninja, turtle, or land",
    "Permanent.Snow":"a snow permanent",
}
WORDS = "zero one two three four five six seven".split()


def profile(script):
    if "$ Dig | " not in script:
        return
    lines = script.strip().splitlines()
    if len(lines)<5 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:"):
        return
    name = lines[0][5:]
    if not re.fullmatch(r"ManaCost:(?:[1-6] )?(?:[WUBRG]{1,2} ){0,3}[WUBRG]{1,2}",lines[1]):
        return
    creature = bool(re.fullmatch(r"Types:(?:Artifact )?Creature [A-Za-z -]+",lines[2]))
    oracle = lines[-1][7:].split(r"\n")
    keys = []
    if creature:
        if not re.fullmatch(r"PT:\d+/\d+",lines[3]):
            return
        for key in lines[4:-3]:
            if key not in ("K:Flying","K:Vigilance","K:Defender") or not oracle or oracle.pop(0).split(" (")[0]!=key[2:]:
                return
            keys.append(key[2:])
        if len(keys)>1 or len(lines)!=7+len(keys):
            return
        trigger = re.fullmatch(r"T:Mode\$ ChangesZone \| Origin\$ Any \| Destination\$ Battlefield \| ValidCard\$ Card.Self \| Execute\$ (\w+) \| TriggerDescription\$ (.+)",lines[-3])
        if not trigger:
            return
        link,desc = trigger.groups()
        prefix = "SVar:"+link+":DB$ Dig | "
    elif lines[2] in ("Types:Sorcery","Types:Instant","Types:Instant Arcane") and len(lines)==5:
        prefix = "A:SP$ Dig | "
    else:
        return
    if not lines[-2].startswith(prefix) or len(oracle)!=1:
        return
    args = {}
    for part in lines[-2][len(prefix):].split(" | "):
        k,sep,v = part.partition("$ ")
        if not sep or k in args:
            return
        args[k]=v
    if not creature:
        desc=args.pop("SpellDescription","")
    rule=oracle[0]
    if desc.replace("CARDNAME","this creature")!=rule or args.pop("Defined","You")!="You":
        return
    n=args.pop("DigNum","")
    take=args.pop("ChangeNum","1")
    selector=args.pop("ChangeValid","any")
    may=args.pop("Optional","False")
    random=args.pop("RestRandomOrder","False")
    reveal=args.pop("Reveal","False")
    rest=args.pop("DestinationZone2","Library")
    if (n not in list("234567") or take not in ("1","2","Any","All")
            or rest not in ("Library","Graveyard") or args.pop("DestinationZone","Hand")!="Hand"
            or args.pop("LibraryPosition2","-1")!="-1" or args
            or any(v not in ("True","False") for v in (may,random,reveal))
            or (random=="True" and rest!="Library")):
        return
    optional=may=="True" or take=="Any"
    n=int(n)
    k=n if take in ("All","Any") else int(take)
    mode="Mill" if rest=="Graveyard" else "Random" if random=="True" else "Bottom"
    end={"Mill":"into your graveyard","Random":"on the bottom of your library in a random order",
         "Bottom":"on the bottom of your library in any order"}[mode]
    start="when this creature enters, " if creature else ""
    top=f"the top {WORDS[n]} cards of your library"
    look=f"look at {top}"
    if selector=="any":
        if optional or k>=n or reveal!="False":
            return
        if n==2:
            end=end.removesuffix(" in any order")
        put=f"put {WORDS[k]} of them into your hand and the {'other' if n==2 else 'rest'} {end}."
        expected={look+". "+put,look+", then "+put}
        visibility=0
    else:
        if not optional:
            return
        noun=NOUN.get(selector,"")+" card"
        if selector=="Creature.powerLE2":
            noun="a creature card with power 2 or less"
        elif selector=="Creature.Mount,Land.Plains":
            noun="a mount creature card or a plains card"
        elif selector not in NOUN:
            return
        if k==1:
            choice=noun
        elif k==n and selector in ("Artifact","Creature","Permanent.Snow"):
            choice="any number of "+noun.split(" ",1)[1]+"s"
        elif k==2 and selector=="Instant,Sorcery":
            choice="up to two instant and/or sorcery cards"
        else:
            return
        if mode=="Mill" and reveal=="True":
            visibility=2
            expected={f"reveal {top}. you may put {choice} from among them into your hand. put the rest {end}."}
            if k==2:
                expected.add(f"reveal {top}. put {choice} from among them into your hand and the rest {end}.")
        else:
            visibility=1
            obj="it" if k==1 else "the revealed cards"
            expected={f"{look}. you may reveal {choice} from among them and put {obj} into your hand. {then}put the rest {end}." for then in ("","then ")}
    normalized=rule.lower().removesuffix(" (artifacts, legendaries, and sagas are historic.)")
    if normalized not in {start+v for v in expected}:
        return
    zh=localized().get(name,"").strip().split(r"\n")[-1]
    if not re.search("[一-龥]",zh) or re.search("[a-zA-Z]{3,}",zh):
        return
    return dict(kind="Modular",event="dig_wave",target="Dig:"+selector,
                ops=[["entry" if creature else "spell",n,k],[mode,int(optional),visibility]],
                creature=creature,keys=keys,trigger=zh,lines=lines[1:4 if creature else 3])


def runtime(script, spec):
    # Some source scripts use Reveal for "look ... may reveal ...".
    # SA distinguishes the entire window from just the chosen cards.
    # Tail Dig treats Any/All as an unbounded change. With zero hits that
    # bypasses the viewer entirely. A cap equal to the look count preserves
    # every subset and keeps even the empty choice visible to the controller.
    _,n,k=spec["ops"][0]
    if n==k and spec["ops"][1][1]:
        script=script.replace(" | Optional$ True","")
        script=re.sub(r"ChangeNum\$ (Any|All) \| ",f"ChangeNum$ {n} | Optional$ True | ",script)
    if spec["ops"][1][2]!=1:
        return script
    return script.replace(" | Reveal$ True","").replace("$ Dig | ","$ Dig | RevealChosen$ True | ")
