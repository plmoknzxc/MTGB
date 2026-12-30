"""SA-only supplement for the five missing HBG faces. Pin both front and assembly."""
NAME = "Viconia, Nightsinger's Disciple"
FRONT = "16b00ef4245935da44b56f423aecdc9ae0f9e077264b4fec0a53c789165c57c9"
SUFFIXES = tuple("Disciple of " + n for n in ("Rebirth","Arcana","Blood","Violence","Strength"))


def variant(symbol, suffix):
    name="Viconia, "+suffix
    lines=[f"Name:{name}", f"ManaCost:1 B {symbol}", "Types:Legendary Creature Elf Cleric", "PT:3/4",
           "A:AB$ ChangeZone | Cost$ 1 | Origin$ Graveyard | Destination$ Exile | ValidTgts$ Card | TgtZone$ Graveyard | Imprint$ True",
           "T:Mode$ Specializes | ValidCard$ Card.Self | Execute$ Duplicate"]
    def conjure(kind, after, optional=False):
        group=", ".join(t+".ExiledWithSource" for t in kind.split())
        limits=" | TargetMin$ 0 | TargetMax$ 1" if optional else ""
        return (f"DB$ MakeCard | ValidTgts$ {group} | TgtZone$ Exile{limits} | DefinedName$ Targeted"
                f" | Conjure$ True | Zone$ Hand | RememberMade$ True | SubAbility$ {after}")
    blue=symbol=="U"
    lines.append("SVar:Duplicate:"+conjure("Creature","Second" if blue else "Grant",blue))
    if blue:
        lines.append("SVar:Second:"+conjure("Instant Sorcery","Grant",True))
    grant="SVar:Grant:DB$ Animate | Defined$ Remembered | Duration$ Perpetual | Keywords$ Prismatic"
    if symbol in "RG":
        p,t=(1,0) if symbol=="R" else (2,2)
        if symbol=="R": grant+=" & Haste"
        grant+=" | SubAbility$ Bonus"
        lines.append(f"SVar:Bonus:DB$ Pump | Defined$ Remembered | Duration$ Perpetual | NumAtt$ {p} | NumDef$ {t} | SubAbility$ Clear")
    elif symbol=="B":
        grant+=" | Triggers$ Blood | SubAbility$ Clear"
        lines+=["SVar:Blood:Mode$ ChangesZone | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Drain",
                "SVar:Drain:DB$ LoseLife | Defined$ Opponent | LifeAmount$ 2 | SubAbility$ Gain",
                "SVar:Gain:DB$ GainLife | Defined$ You | LifeAmount$ 2"]
    elif symbol=="W":
        grant+=" | SubAbility$ Offer"
        lines.append("SVar:Offer:DB$ ChangeZone | Defined$ Remembered | Origin$ Hand | Destination$ Battlefield | Optional$ True | ConditionDefined$ Remembered | ConditionPresent$ Card.cmcLE3 | SubAbility$ Clear")
    else:
        grant+=" | SubAbility$ Clear"
    lines.extend([grant,"SVar:Clear:DB$ Cleanup | ClearRemembered$ True","Oracle:"])
    return "\n".join(lines)+"\n"
