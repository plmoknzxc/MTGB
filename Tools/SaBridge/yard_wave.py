"""Pair one graveyard selector with one destination, retaining the original SA script."""

OWN = {
    "Creature.Other+YouOwn": "creature", "Artifact.YouOwn+Other": "artifact",
    "Creature.YouOwn+cmcLE2":"creature", "Creature.YouOwn+cmcLE3":"creature",
    "Artifact.YouOwn+cmcLE1":"artifact", "Permanent.YouOwn+cmcLE3":"permanent",
    "Card.nonCreature+nonLand+YouOwn":"noncreature, nonland",
    "Land.Basic+YouOwn":"basic land", "Creature.Artifact+YouOwn":"artifact creature",
    "Creature.YouOwn,Enchantment.YouOwn":"creature or enchantment",
    "Aura.YouOwn,Equipment.YouOwn":"aura or equipment",
    "Elf.YouOwn+Other":"elf", "Mercenary.YouOwn":"mercenary", "Knight.YouOwn":"knight","Zombie.YouOwn":"zombie",
    "Card.Goblin+YouOwn":"goblin", "Creature.Vampire+YouOwn,Creature.Wizard+YouOwn":"vampire or wizard creature",
    "Spirit.YouOwn,Instant.YouOwn,Sorcery.YouOwn":"spirit, instant, or sorcery",
    "Card.Green+YouOwn":"green", "Card.Arcane+YouOwn":"arcane",
}
ANY = {"Card":"card","Creature":"creature card","Land":"land card",
       "Artifact,Instant,Sorcery":"artifact, instant, or sorcery card"}
OPP = {"Card.OppOwn":"card","Creature.OppOwn":"creature card"}


def parse(args, selector):
    from target_chain import RECOVER
    if args.pop("Origin",None)!="Graveyard" or args.pop("TgtZone","Graveyard")!="Graveyard":
        return
    owner="your"
    if selector in RECOVER:
        noun=RECOVER[selector]
    elif selector in OWN:
        noun=OWN[selector]+" card"
        if "+cmcLE" in selector:
            noun+=" with mana value "+selector[-1]+" or less"
    elif selector in ANY:
        owner,noun="a",ANY[selector]
    elif selector in OPP:
        owner,noun="an opponent's",OPP[selector]
    else:
        return
    target=("another " if "Other" in selector else "")+"target "+noun
    source=target+" from "+owner+" graveyard"
    dest=args.pop("Destination",None)
    if dest=="Hand" and owner=="your":
        op,rule="YardHand","return "+source+" to your hand."
    elif dest=="Exile":
        op,rule="YardExile","exile "+source+"."
    elif dest=="Library":
        pos=args.pop("LibraryPosition",None)
        if pos not in ("0","-1"):
            return
        op,where=("YardTop","on top") if pos=="0" else ("YardBottom","on the bottom")
        whose="your" if owner=="your" else "its owner's"
        rule=f"put {source} {where} of {whose} library."
    elif dest=="Battlefield":
        tapped=args.pop("Tapped","False")
        if tapped not in ("True","False"):
            return
        op="YardTapped" if tapped=="True" else "YardPlay"
        if owner=="your":
            rule="return "+source+" to the battlefield"
        elif args.pop("GainControl",None)=="True":
            rule=f"put {target} from {owner} graveyard onto the battlefield under your control"
        else:
            return
        rule+=(" tapped" if tapped=="True" else "")+"."
    else:
        return
    if args:
        return
    return [[op,0,0]],[rule]
