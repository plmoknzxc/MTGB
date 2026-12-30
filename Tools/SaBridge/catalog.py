"""Build the local duel allowlist from the locked SA scripts and MTGB printing IDs."""
from collections import Counter, defaultdict
from card_data import printing_catalog
import hashlib
import io
import json
import os
import reprints
from pathlib import Path
import re
import subprocess
import tarfile
from activated import SAC_CHOICES, activated_family, split_sacrifice
from damage import scaling_damage
from evasion import COMBAT_KEYWORDS, evasion_creature
from conditional_boost import conditional_boost
from growth import growth_trigger
from trigger_search import entry_search
from trigger_boost import PROWESS_EVENT, PROWESS_LINES, trigger_boost

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "Assets/StreamingAssets"
BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest"}
ORIGINAL = {"M10/246": "Forest", "M10/234": "Island", "M10/203": "Runeclaw Bear",
            "M10/172": "Centaur Courser", "M10/173": "Craw Wurm", "M10/217": "Pithing Needle",
            "M10/61": "Merfolk Looter", "MTGBU/19": "Treetop Recluse"}


def write(path, text):
    data = text.encode("utf-8")
    if not path.exists() or path.read_bytes() != data:
        path.write_bytes(data)


def safe_counter(fields, desc):
    """One spell on the stack, with optional fixed denial cost and exile replacement."""
    if fields.pop("TargetType", None) != "Spell":
        return False
    target = fields.pop("ValidTgts", "")
    fields.pop("TgtPrompt", None)
    filters = {
        "Card": "spell", "Creature": "creature spell", "nonCreature": "noncreature spell",
        "Instant": "instant spell", "Sorcery": "sorcery spell", "Instant,Sorcery": "instant or sorcery spell",
        "Artifact": "artifact spell", "nonArtifact": "nonartifact spell",
        "Artifact,Enchantment": "artifact or enchantment spell", "Artifact,Creature": "artifact or creature spell",
        "Creature,Sorcery": "creature or sorcery spell", "Creature,Enchantment": "creature or enchantment spell",
        "Creature,Planeswalker": "creature or planeswalker spell", "Creature,Aura": "creature or Aura spell",
        "Colorless": "colorless spell", "Blue": "blue spell", "nonBlue": "nonblue spell",
        "Red,Green": "red or green spell", "MultiColor": "multicolored spell",
        "cmcEQ2": "spell with mana value 2", "cmcLE3": "spell with mana value 3 or less",
        "cmcLE4": "spell with mana value 4 or less", "cmcGE4": "spell with mana value 4 or greater",
        "Creature.powerLE2,Creature.toughnessLE2": "creature spell with power or toughness 2 or less",
    }
    noun = filters.get(",".join(v.removeprefix("Card.") for v in target.split(",")))
    if not noun:
        return False
    rule = "Counter target " + noun
    if "UnlessCost" in fields:
        amount = fields.pop("UnlessCost")
        if amount not in {"1", "2", "3", "4"} or fields.pop("UnlessPayer", "TargetedController") != "TargetedController":
            return False
        rule += " unless its controller pays {" + amount + "}"
    rule += "."
    if fields.get("Destination") == "Exile":
        del fields["Destination"]
        rule += " If that spell is countered this way, exile it instead of putting it into its owner's graveyard."
    return not fields and desc == rule


def safe_cantrip(lines):
    """Only a verified primary action followed by the controller drawing exactly one."""
    if len(lines) != 6 or not lines[-1].endswith("\\nDraw a card."):
        return False
    sub = re.fullmatch(r"SVar:(\w+):DB\$ Draw \| (?:Defined\$ You \| )?NumCards\$ 1(?: \| SpellDescription\$ Draw a card\.)?", lines[4])
    if not sub:
        return False
    link = " | SubAbility$ " + sub[1] + " | "
    if lines[3].count(link) != 1:
        return False
    primary = lines[3].replace(link, " | ").removesuffix(" Draw a card.")
    oracle = lines[-1].removesuffix("\\nDraw a card.")
    if not primary.startswith(("A:SP$ ChangeZone ", "A:SP$ Destroy ", "A:SP$ Counter ",
                               "A:SP$ DealDamage ", "A:SP$ Pump ", "A:SP$ Mill ", "A:SP$ GainLife ")):
        return False
    return safe_spell(lines[:3] + [primary, oracle])


DESTROY_GROUPS = {
    "Creature": ("all creatures",), "Land": ("all lands",), "Artifact": ("all artifacts",),
    "Enchantment": ("all enchantments",), "Creature,Land": ("all creatures and lands",),
    "Artifact,Enchantment": ("all artifacts and enchantments",),
    "Forest": ("all Forests",), "Island": ("all Islands",), "Plains": ("all Plains",),
    "Land.nonBasic": ("all nonbasic lands",), "Permanent.White": ("all white permanents",),
    "Creature.Green": ("all green creatures",), "Creature.Black": ("all black creatures",),
    "Creature.White": ("all white creatures",), "Creature.nonWhite": ("all nonwhite creatures",),
    "Creature.nonEnchantment": ("all nonenchantment creatures",),
    "Creature.nonArtifact": ("all nonartifact creatures",),
    "Creature.tapped": ("all tapped creatures",), "Creature.withFlying": ("all creatures with flying",),
    "Creature.YouDontCtrl": ("all creatures you don't control",),
    "Permanent.nonLand": ("all nonland permanents",),
    "Permanent.nonLand+OppCtrl": ("all nonland permanents your opponents control",),
    "Permanent.nonArtifact": ("all nonartifact permanents",),
    "Artifact,Creature,Land": ("all artifacts, creatures, and lands",),
    "Creature.cmcLE3": ("each creature with mana value 3 or less", "all creatures with mana value 3 or less"),
    "Creature.powerGE4": ("all creatures with power 4 or greater",),
    "Creature.toughnessGE4": ("all creatures with toughness 4 or greater",),
    "Artifact.nonLand+cmcLE4": ("each nonland artifact with mana value 4 or less",),
    "Goblin": ("all Goblins",),
}


MASS_DAMAGE = {
    ("Creature", ""): "each creature",
    ("Creature.nonArtifact", ""): "each nonartifact creature",
    ("Creature.OppCtrl", ""): "each creature your opponents control",
    ("Creature.withFlying", ""): "each creature with flying",
    ("Creature.withoutFlying", ""): "each creature without flying",
    ("Creature.withoutFlying,Creature.OppCtrl", ""): "each creature except for creatures you control with flying",
    ("Creature.nonPirate", ""): "each non-Pirate creature",
    ("Creature.nonDragon", ""): "each non-Dragon creature",
    ("Creature.White,Creature.Blue", ""): "each white and/or blue creature",
    ("Creature,Planeswalker", ""): "each creature and each planeswalker",
    ("Creature", "Player"): "each creature and each player",
    ("Creature.OppCtrl", "Player.Opponent"): "each opponent and each creature they control",
    ("Creature.OppCtrl,Planeswalker.OppCtrl", "Player.Opponent"):
        "each opponent and each creature and planeswalker they control",
}


def safe_spell(lines):
    """Only a single fixed effect with no choices beyond one required target."""
    if len(lines) != 5 or not lines[3].startswith("A:SP$ ") or not lines[4].startswith("Oracle:"):
        return False
    fields = {}
    for part in lines[3][2:].split(" | "):
        key, sep, value = part.partition("$ ")
        if not sep or not value or key in fields:
            return False
        fields[key] = value
    effect = fields.pop("SP")
    desc = fields.pop("SpellDescription", "").replace("CARDNAME", lines[0][5:])
    if desc != lines[4][7:].replace("CARDNAME", lines[0][5:]) or "\\n" in desc:
        return False
    if effect == "Counter":
        return safe_counter(fields, desc)
    if effect == "DestroyAll":
        group = fields.pop("ValidCards", "")
        if fields not in ({}, {"NoRegen": "True"}):
            return False
        suffix = " They can't be regenerated." if fields else ""
        return any(desc == f"Destroy {noun}.{suffix}" for noun in DESTROY_GROUPS.get(group, ()))
    if desc.count(".") != 1:
        return False
    if effect == "ChangeZoneAll":
        noun = {"Creature": "creatures", "Land": "lands", "Permanent": "permanents",
                "Artifact,Enchantment": "artifacts and enchantments"}.get(fields.pop("ChangeType", ""))
        return bool(noun) and fields.get("Origin") == "Battlefield" and len(fields) == 2 and (
            fields.get("Destination") == "Hand" and desc == f"Return all {noun} to their owners' hands."
            or fields.get("Destination") == "Exile" and desc == f"Exile all {noun}.")
    if effect == "DamageAll":
        amount = fields.pop("NumDmg", "")
        subject = MASS_DAMAGE.get((fields.pop("ValidCards", ""), fields.pop("ValidPlayers", "")))
        return bool(subject and re.fullmatch("[1-9]", amount) and not fields
                    and desc == f"{lines[0][5:]} deals {amount} damage to {subject}.")
    target = fields.pop("ValidTgts", None)
    fields.pop("TgtPrompt", None)
    players = {"Player", "Opponent", "Player,Planeswalker"}
    permanents = {"Creature", "Artifact", "Enchantment", "Land", "Artifact,Enchantment",
                  "Creature,Artifact", "Artifact,Creature", "Permanent", "Creature.OppCtrl",
                  "Creature.YouCtrl", "Creature.withFlying", "Creature.tapped"}
    def fixed(key):
        return set(fields) == {key} and re.fullmatch(r"[1-9]\d?", fields[key]) is not None
    if effect == "DealDamage":
        return target in players | {"Creature", "Any", "Creature.withFlying"} and fixed("NumDmg")
    if effect == "Mill":
        return target in ("Player", "Opponent") and fixed("NumCards")
    if effect in ("Draw", "GainLife"):
        if not target and fields.pop("Defined", "You") != "You":
            return False
        return target in (None, "Player") and fixed("NumCards" if effect == "Draw" else "LifeAmount")
    if effect == "Destroy":
        return target in permanents and not fields
    if effect == "ChangeZone":
        return target in permanents and fields in (
            {"Origin": "Battlefield", "Destination": "Hand"},
            {"Origin": "Battlefield", "Destination": "Exile"})
    if effect == "Pump":
        if (target not in ("Creature", "Creature.YouCtrl") or set(fields) != {"NumAtt", "NumDef"}
                or not all(re.fullmatch(r"\+[1-9]", n) for n in fields.values())):
            return False
        subject = PUMP_TARGETS[target][0].capitalize()
        return desc == f"{subject} gets {fields['NumAtt']}/{fields['NumDef']} until end of turn."
    return False


def reveal_filter(value):
    valid, _, hint = value.partition("/")
    types = valid.replace(";", ",").split(",")
    if not (len(types) == 2 and len(set(types)) == 2 and set(types) <= BASICS
            or types in (["Elf"], ["Merfolk"], ["Giant"], ["Faerie"], ["Goblin"])):
        return None
    label = " or ".join(types)
    if hint and hint != label + " card":
        return None
    return ("an " if types[0] in {"Island", "Elf"} else "a ") + label


def conditional_land(body):
    """Return the verified printed rule and number of consumed script lines."""
    if len(body) < 2:
        return None
    fields = {}
    for part in body[0].split(" | "):
        key, sep, value = part.partition("$ ")
        if not sep or key in fields:
            return None
        fields[key] = value
    key = fields.pop("ReplaceWith", "")
    if key not in ("ETBTapped", "LandTapped"):
        return None
    prefix = f"SVar:{key}:DB$ Tap | Defined$ Self | ETB$ True"
    if not body[1].startswith(prefix):
        return None
    suffix = body[1][len(prefix):]
    consumed = 2
    reveal = re.fullmatch(r" \| UnlessCost\$ Reveal<1/([^>]+)> \| UnlessPayer\$ You", suffix)
    if reveal:
        label = reveal_filter(reveal[1])
        if not label:
            return None
        rule = (f"As this land enters, you may reveal {label} card from your hand. "
                "If you don't, this land enters tapped.")
        if fields != {"R:Event": "Moved", "ValidCard": "Card.Self", "Destination": "Battlefield",
                      "ReplacementResult": "Updated", "Description": rule}:
            return None
        return rule, consumed
    if not suffix:
        valid = fields.pop("IsPresent", "")
        compare = fields.pop("PresentCompare", "")
    elif match := re.fullmatch(r" \| ConditionPresent\$ (.+) \| ConditionCompare\$ (\w+)", suffix):
        valid, compare = match.groups()
    elif (len(body) >= 3 and body[2].startswith("SVar:X:Count$Valid ") and
          (match := re.fullmatch(r" \| ConditionCheckSVar\$ X \| ConditionSVarCompare\$ (\w+)", suffix))):
        valid, compare = body[2].removeprefix("SVar:X:Count$Valid "), match[1]
        consumed = 3
    else:
        return None
    if valid in ("Land.YouCtrl", "Land.YouCtrl+Other", "Land.Other+YouCtrl"):
        if compare not in ("GE3", "LT2", "LE1"):
            return None
        condition = "two or fewer other lands" if compare == "GE3" else "two or more other lands"
    elif valid == "Land.Basic+YouCtrl" and compare == "LT2":
        condition = "two or more basic lands"
    elif valid == "Planeswalker.YouCtrl" and compare == "EQ0":
        condition = "a planeswalker"
    elif valid == "Player.lifeLE13" and compare == "EQ0" and suffix:
        condition = None
    elif compare == "EQ0" and re.fullmatch(r"[A-Za-z]+\.YouCtrl,[A-Za-z]+\.YouCtrl",valid):
        types = [s.removesuffix(".YouCtrl") for s in valid.split(",")]
        if set(types) - BASICS or len(set(types)) != 2:
            return None
        condition = " or ".join(("an " if s == "Island" else "a ") + s for s in types)
    else:
        return None
    rule = ("This land enters tapped unless you control " + condition + "." if condition else
            "This land enters tapped unless a player has 13 or less life.")
    if fields != {"R:Event": "Moved", "ValidCard": "Card.Self", "Destination": "Battlefield",
                  "ReplacementResult": "Updated", "Description": rule}:
        return None
    return rule, consumed


def land_entry_script(script):
    # At the pinned revision ConditionPresent scans battlefield objects. Use
    # SA's player aggregate so either player's current life affects entry.
    predicate = "ConditionPresent$ Player.lifeLE13 | ConditionCompare$ EQ0"
    if predicate not in script and "UnlessCost$ Reveal<1/" not in script:
        return script
    lines = script.strip().splitlines()
    if len(lines) == 7 and lines[2] == "Types:Land" and safe_mana(lines):
        if lines[4].endswith(" | " + predicate):
            return script.replace(predicate, "ConditionCheckSVar$ X | ConditionSVarCompare$ GE14\nSVar:X:PlayerCountPlayers$LowestLifeTotal")
        # SA expects comma-separated subtype alternatives.
        return script.replace("Reveal<1/Plains;Island/", "Reveal<1/Plains,Island/")
    return script


def conditional_mana(lines):
    """Verify both the restriction and the exact output, including its printed wording."""
    if lines[0] == "Name:Mox Opal":
        rule = "Add one mana of any color. Activate only if you control three or more artifacts."
        return lines[1:] == ["ManaCost:0", "Types:Legendary Artifact",
            "A:AB$ Mana | Cost$ T | Produced$ Any | Metalcraft$ True | SpellDescription$ " + rule,
            "Oracle:Metalcraft — {T}: " + rule]
    if lines[1:3] != ["ManaCost:no cost", "Types:Land"]:
        return False
    if lines[0] == "Name:Temple of the False God":
        rule = "Add {C}{C}. Activate only if you control five or more lands."
        return lines[3:] == [
            "A:AB$ Mana | Cost$ T | Produced$ C C | IsPresent$ Land.YouCtrl | PresentCompare$ GE5 | SpellDescription$ " + rule,
            "Oracle:{T}: " + rule]
    if len(lines) != 6 or not lines[0].endswith(" Verge"):
        return False
    basic = dict(Plains="W", Island="U", Swamp="B", Mountain="R", Forest="G")
    produced = "A:AB$ Mana | Cost$ T | Produced$ "
    first = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ ([WUBRG]) \| SpellDescription\$ Add \{\1\}\.", lines[3])
    pair = re.search(r" \| IsPresent\$ (\w+)\.YouCtrl,(\w+)\.YouCtrl \| ", lines[4])
    if not first or not pair or any(t not in basic for t in pair.groups()):
        return False
    other = {basic[t] for t in pair.groups()} - {first[1]}
    if len(other) != 1 or pair[1] == pair[2]:
        return False
    second = other.pop()
    def land(t):
        return ("an " if t == "Island" else "a ") + t
    add = "Add {" + second + "}."
    rule = add + f" Activate only if you control {land(pair[1])} or {land(pair[2])}."
    # A few scripts omit the redundant condition in SpellDescription. The
    # actual predicate and the complete Oracle text must both still match.
    prefix = produced + second + pair[0] + "SpellDescription$ "
    return (lines[4] in (prefix + add, prefix + rule)
            and lines[5] == "Oracle:{T}: Add {" + first[1] + "}.\\n{T}: " + rule)


def safe_mana(lines):
    """Match each mana source, cost and optional draw ability to the complete printed rule."""
    types = lines[2].removeprefix("Types:").split()
    land = "Land" in types
    creature = "Creature" in types
    if land:
        if lines[1] != "ManaCost:no cost" or set(types) - BASICS - {
                "Artifact", "Basic", "Snow", "Land", "Gate", "Desert", "Cave", "Planet"}:
            return False
    elif not (types == ["Artifact"] or creature and (
            types[:1] == ["Creature"] or types[:2] in (["Snow", "Creature"], ["Legendary", "Creature"]))):
        return False
    if not lines[-1].startswith("Oracle:"):
        return False
    body = lines[3:-1]
    rules = lines[-1][7:].split("\\n")
    printed = []
    if creature:
        if not body or not re.fullmatch(r"PT:\d+/[1-9]\d*", body.pop(0)):
            return False
        if body[:1] == ["K:Flying"]:
            body.pop(0)
            printed.append("Flying")
    colors = []
    for t in types:
        if t in BASICS:
            colors.append(dict(Plains="W", Island="U", Swamp="B", Mountain="R", Forest="G")[t])
    def production(symbols):
        tokens = ["{" + s + "}" for s in symbols]
        if len(set(tokens)) == 1:
            return "Add " + "".join(tokens) + "."
        return "Add " + (", ".join(tokens[:-1]) + ", or " + tokens[-1]
                         if len(tokens) > 2 else " or ".join(tokens)) + "."
    if len(body) == 1 and not colors and not printed:
        # Printed pairs are produced together. Combo sources instead offer
        # a choice of one colour and must continue through their own checks.
        fixed = re.fullmatch(r"A:AB\$ Mana \| Cost\$ (1 )?T \| Produced\$ ([WUBRGC](?: [WUBRGC]){1,2}) \| SpellDescription\$ (.+)", body[0])
        if fixed and len(set(fixed[2].split())) > 1:
            rule = "Add " + "".join("{" + c + "}" for c in fixed[2].split()) + "."
            return fixed[3] == rule and rules == [("{1}, " if fixed[1] else "") + "{T}: " + rule]
        if body[0].startswith("A:AB$ Mana | Cost$ T | Produced$ Any | Amount$ 3 | "):
            rule = "Add three mana of any one color."
            return (body[0] == "A:AB$ Mana | Cost$ T | Produced$ Any | Amount$ 3 | SpellDescription$ " + rule
                    and rules == ["{T}: " + rule])
    if colors:
        printed.append("({T}: " + production(colors) + ")")
    if body and body[0].startswith("R:"):
        noun = "land" if land else "artifact"
        tapped = f"This {noun} enters tapped."
        shock = "As this land enters, you may pay 2 life. If you don't, it enters tapped."
        prefix = "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | "
        if body[0].startswith("R:Event$ Moved | Destination$ Battlefield | ValidCard$ Card.Self | "):
            prefix = "R:Event$ Moved | Destination$ Battlefield | ValidCard$ Card.Self | "
        replacement = "ReplacementResult$ Updated | ReplaceWith$ ETBTapped"
        tap = "SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True"
        used = 2
        if land and (condition := conditional_land(body)):
            rule, used = condition
            printed.append(rule)
        elif colors and body[:2] == [prefix + replacement + " | Description$ " + shock,
                                   tap + " | UnlessCost$ PayLife<2> | UnlessPayer$ You"]:
            printed.append(shock)
        elif len(body) >= 2 and body[1] == tap and body[0] in {
                prefix + result + " | Description$ " + tapped for result in
                (replacement, "ReplaceWith$ ETBTapped | ReplacementResult$ Updated")}:
            printed.append(tapped)
        elif land and body[:2] == [
                prefix + "ReplaceWith$ LandTapped | ReplacementResult$ Updated | Description$ " + tapped,
                "SVar:LandTapped:DB$ Tap | Defined$ Self | ETB$ True"]:
            printed.append(tapped)
        else:
            return False
        body = body[used:]
    if body and body[0].startswith("T:"):
        gain = "When this land enters, you gain 1 life."
        if not land or len(body) < 2:
            return False
        if any(body[0] == ("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | "
                           f"Execute$ {ref} | TriggerDescription$ " + gain)
               and body[1] in (f"SVar:{ref}:DB$ GainLife | Defined$ You | LifeAmount$ 1",
                               f"SVar:{ref}:DB$ GainLife | LifeAmount$ 1")
               for ref in ("TrigGain", "TrigGainLife")):
            printed.append(gain)
        elif (printed and printed[-1] == "This land enters tapped." and len(rules) > len(printed)
              and safe_entry(body[0], body[1], "land")
              and arrangement_rule(rules[len(printed)]) == arrangement_rule(body[0].split(" | TriggerDescription$ ")[1])):
            printed.append(rules[len(printed)])
        else:
            return False
        body = body[2:]
    if colors:
        return not body and printed == rules
    noun = "land" if land else "artifact"
    if not creature and len(body) >= 2 and body[-1].startswith("A:AB$ Draw "):
        draw = re.fullmatch(r"A:AB\$ Draw \| Cost\$ ((?:[1-9]|[WUBRG](?:/?[WUBRG])?)(?: [WUBRG](?:/?[WUBRG])?)*) T Sac<1/CARDNAME> \| (?:Defined\$ You \| )?NumCards\$ ([123]) \| SpellDescription\$ (.+)", body[-1])
        if not draw:
            return False
        cost, number, text = draw.groups()
        mana = "".join("{" + "/".join(symbol.replace("/", "")) + "}" for symbol in cost.split())
        if (text != {"1": "Draw a card.", "2": "Draw two cards.", "3": "Draw three cards."}[number]
                or rules[-1] != mana + ", {T}, Sacrifice this " + noun + ": " + text):
            return False
        body, rules = body[:-1], rules[:-1]
    constant = "A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}."
    if not creature and len(body) == 3 and body[0] == constant:
        printed.append("{T}: Add {C}.")
        body = body[1:]
    if not creature and len(body) == 2:
        pain = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ (Any|Combo [WUBRG] [WUBRG]|C \| Amount\$ 2) \| SubAbility\$ (DB\w+) \| SpellDescription\$ (.+)", body[0])
        if not pain:
            return False
        produced, sub, desc = pain.groups()
        dmg = re.fullmatch("SVar:" + sub + r":DB\$ DealDamage \| Defined\$ You \| NumDmg\$ ([123])", body[1])
        if not dmg:
            return False
        add = ("Add one mana of any color." if produced == "Any" else
               production(["C", "C"] if produced.startswith("C |") else produced.split()[1:]))
        return (desc == f"{add} This {noun} deals {dmg[1]} damage to you."
                and rules == printed + ["{T}: " + desc])
    if not creature and body == ["A:AB$ Mana | Cost$ T | Produced$ C | Amount$ 2 | SpellDescription$ Add {C}{C}."]:
        return rules == printed + ["{T}: Add {C}{C}."]
    if len(body) != 1:
        return False
    pay_life = not creature and body[0].startswith("A:AB$ Mana | Cost$ T PayLife<1> | ")
    if pay_life:
        body[0] = body[0].replace("T PayLife<1>", "T", 1)
    match = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ (Any|[WUBRGC](?: [WUBRGC]){0,3}|Combo [WUBRG](?: [WUBRG]){1,4}) \| SpellDescription\$ (.+)", body[0])
    if not match:
        return False
    output, description = match.groups()
    symbols = output.removeprefix("Combo ").split()
    if output == "Any":
        expected = "Add one mana of any color."
    elif output.startswith("Combo ") == (len(set(symbols)) > 1):
        expected = production(symbols)
    else:
        return False
    printed.append(("{T}, Pay 1 life: " if pay_life else "{T}: ") + expected)
    return description == expected and rules == printed


def safe_land_search(lines):
    """Only self searches into play. A failed search still shuffles the library."""
    if len(lines) not in (5, 7) or not lines[-1].startswith("Oracle:"):
        return False
    land = lines[2] == "Types:Land"
    if land:
        if lines[1] != "ManaCost:no cost":
            return False
    elif len(lines) != 5 or lines[2] != "Types:Sorcery" or not re.fullmatch(r"ManaCost:[1-9] G", lines[1]):
        return False
    ability = "A:AB$ ChangeZone" if land else "A:SP$ ChangeZone"
    prefix = ""
    if len(lines) == 7:
        if lines[3:5] != [
                "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplacementResult$ Updated | ReplaceWith$ ETBTapped | Description$ This land enters tapped.",
                "SVar:ETBTapped:DB$ Tap | Defined$ Self | ETB$ True"]:
            return False
        prefix = "This land enters tapped.\\n"
    head, *params = lines[-2].split(" | ")
    if head != ability:
        return False
    fields = {}
    for part in params:
        key, sep, value = part.partition("$ ")
        if not sep or not value or key in fields:
            return False
        fields[key] = value
    if land:
        cost = fields.pop("Cost", "")
        if cost not in ("T Sac<1/CARDNAME>", "T PayLife<1> Sac<1/CARDNAME>"):
            return False
        prefix += "{T}, " + ("Pay 1 life, " if "PayLife" in cost else "") + "Sacrifice this land: "
    if (fields.pop("Origin", "") != "Library" or fields.pop("Destination", "") != "Battlefield"
            or fields.pop("Shuffle", "True") != "True"):
        return False
    text = fields.pop("SpellDescription", "")
    if prefix + text != lines[-1][7:]:
        return False
    quantity = fields.pop("ChangeNum", "1")
    tapped = fields.pop("Tapped", "False")
    types = fields.pop("ChangeType", "")
    if fields or tapped not in ("True", "False"):
        return False
    if quantity == "2" and not land and types == "Land.Basic" and tapped == "True":
        return text == ("Search your library for up to two basic land cards, "
                        "put them onto the battlefield tapped, then shuffle.")
    if quantity != "1":
        return False
    if types == "Land.Basic":
        phrase = "a basic land"
    elif types == "Land.Snow":
        phrase = "a snow land"
    elif types == "Land.Plains,Land.Island,Land.Swamp,Land.Mountain":
        phrase = "a Plains, Island, Swamp, or Mountain"
    else:
        parts = [s.removeprefix("Land.") for s in types.split(",")]
        if len(parts) not in (1, 2) or not set(parts) <= BASICS:
            return False
        phrase = ("an " if parts[0] == "Island" else "a ") + " or ".join(parts)
    how = " tapped" if tapped == "True" else ""
    return text in {f"Search your library for {phrase} card, put {it} onto the battlefield{how}, then shuffle."
                    for it in ("it", "that card")}


# ValidTgts, expected printed phrase and the name used by the existing target window.
TARGETS = {
    "Creature": ("target creature", "目标生物"),
    "Creature.OppCtrl": ("target creature an opponent controls", "目标由对手操控的生物"),
    "Creature.YouCtrl": ("target creature you control", "目标由你操控的生物"),
    "Creature.Other": ("another target creature", "另一个目标生物"),
    "Creature.withFlying": ("target creature with flying", "目标具飞行异能的生物"),
    "Creature.nonBlack": ("target nonblack creature", "目标非黑色生物"),
    "Land": ("target land", "目标地"),
    "Land.nonBasic": ("target nonbasic land", "目标非基本地"),
    "Artifact": ("target artifact", "目标神器"),
    "Enchantment": ("target enchantment", "目标结界"),
    "Artifact,Enchantment": ("target artifact or enchantment", "目标神器或结界"),
    "Artifact,Enchantment,Land": ("target artifact, enchantment, or land", "目标神器、结界或地"),
    "Artifact.OppCtrl,Enchantment.OppCtrl": ("target artifact or enchantment an opponent controls", "目标由对手操控的神器或结界"),
    "Artifact.YouCtrl,Creature.YouCtrl": ("target artifact or creature you control", "目标由你操控的神器或生物"),
    "Permanent": ("target permanent", "目标永久物"),
    "Player": ("target player", "目标牌手"),
    "Opponent": ("target opponent", "目标对手"),
    "Player,Planeswalker": ("target player or planeswalker", "目标牌手或鹏洛客"),
    "Opponent,Planeswalker": ("target opponent or planeswalker", "目标对手或鹏洛客"),
    "Any": ("any target", "任意一个目标"),
}


def targeted_entry(effect, desc):
    """Match the entire mandatory trigger against its printed text before admission."""
    op, *parts = effect.split(" | ")
    fields = {}
    for part in parts:
        key, sep, value = part.partition("$ ")
        if not sep or not value or key in fields:
            return None
        fields[key] = value
    valid = fields.pop("ValidTgts", "")
    if op == "PutCounter":
        spec = counter_rule(valid, fields, entry=True)
        if spec and desc == "When this creature enters, " + spec[0].lower():
            return spec[1]
        return None
    if valid not in TARGETS:
        return None
    fields.pop("TgtPrompt", None)
    target, zh = TARGETS[valid]
    def checked(text, chinese):
        return chinese if desc == "When this creature enters, " + text else None
    if op in ("Tap", "Untap", "Destroy") and not fields:
        verb = {"Tap": "横置", "Untap": "重置", "Destroy": "消灭"}[op]
        return checked(f"{op.lower()} {target}.", f"{verb}{zh}。")
    if op == "ChangeZone" and fields == {"Origin": "Battlefield", "Destination": "Hand"}:
        return checked(f"return {target} to its owner's hand.", f"将{zh}移回其拥有者手上。")
    if op == "DealDamage" and set(fields) == {"NumDmg"} and re.fullmatch("[1-9]", fields["NumDmg"]):
        n = fields["NumDmg"]
        return checked(f"it deals {n} damage to {target}.", f"此生物对{zh}造成{n}点伤害。")
    if op == "Pump" and set(fields) <= {"NumAtt", "NumDef"} and fields:
        stats = fields.get("NumAtt", "+0") + "/" + fields.get("NumDef", "+0")
        if re.fullmatch(r"[+-]\d/[+-]\d", stats):
            return checked(f"{target} gets {stats} until end of turn.", f"{zh}得{stats}直到回合结束。")
    if valid in ("Player", "Opponent") and re.fullmatch("[1-9]", fields.get("NumCards", "")):
        n = int(fields["NumCards"])
        number = "zero a two three four five six seven eight nine".split()[n]
        cards = "a card" if n == 1 else number + " cards"
        if op == "Mill" and set(fields) == {"NumCards"}:
            return checked(f"{target} mills {cards}.", f"{zh}磨{n}张牌。")
        if op == "Discard" and fields == {"NumCards": str(n), "Mode": "TgtChoose"}:
            return checked(f"{target} discards {cards}.", f"{zh}弃{n}张牌。")
    return None


def arrangement_rule(rule):
    return re.sub(r" \((?:Look at the top |To scry [1-4], look at the top )[^()]+\)$", "", rule)


def safe_arrange_spell(lines):
    if len(lines) != 6 or not lines[-1].startswith("Oracle:"):
        return False
    rule = ". ".join(arrangement_rule(s).removesuffix(".") for s in lines[-1][7:].split("\\n")) + "."
    for kind, field in (("Scry", "ScryNum"), ("Surveil", "Amount")):
        for n in range(1, 5):
            ability = f"A:SP$ {kind} | {field}$ {n} | SubAbility$ DBDraw | SpellDescription$ "
            draw = "SVar:DBDraw:DB$ Draw | Defined$ You | NumCards$ 1"
            if lines[3:5] == [ability + f"{kind} {n}.", draw + " | SpellDescription$ Draw a card."]:
                return rule == f"{kind} {n}. Draw a card."
            if lines[3:5] == [ability + f"{kind} {n}, then draw a card.", draw]:
                return rule == f"{kind} {n}, then draw a card."
    return False


def safe_entry(trigger, effect, noun):
    """Match one mandatory self-entry trigger with a fixed effect."""
    head = "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ "
    key, _, desc = trigger.removeprefix(head).partition(" | TriggerDescription$ ")
    prefix = f"SVar:{key}:DB$ "
    if not trigger.startswith(head) or not key.isalpha() or not effect.startswith(prefix):
        return False
    for kind, field in (("Scry", "ScryNum"), ("Surveil", "Amount")):
        for n in range(1, 2 if noun == "land" else 5):
            if effect in (prefix + f"{kind} | {field}$ {n}", prefix + f"{kind} | Defined$ You | {field}$ {n}"):
                return arrangement_rule(desc) == f"When this {noun} enters, {kind.lower()} {n}."
    if noun == "land":
        return False
    if noun == "creature" and "ValidTgts$ " in effect:
        return bool(targeted_entry(effect[len(prefix):], desc))
    match = re.fullmatch(r"(Draw|Mill|GainLife) \| (?:Defined\$ You \| )?(NumCards|LifeAmount)\$ ([1-9])",
                         effect[len(prefix):])
    if not match:
        return False
    kind, field, amount = match.groups()
    if (kind == "GainLife") != (field == "LifeAmount"):
        return False
    n = int(amount)
    number = "zero one two three four five six seven eight nine".split()[n]
    phrase = {"Draw": "draw a card" if n == 1 else f"draw {number} cards",
              "Mill": "mill a card" if n == 1 else f"mill {number} cards",
              "GainLife": f"you gain {n} life"}[kind]
    return desc == f"When this {noun} enters, {phrase}."


def safe_cycling(lines):
    """Validate the extra hand action independently from the printed permanent/spell."""
    if len(lines) < 5 or not lines[-1].startswith("Oracle:"):
        return False
    keyword = lines[-2]
    draw = re.fullmatch(r"K:Cycling:([1-9]|[WUBRG]|[1-9] [WUBRG]|PayLife<2>)", keyword)
    find = re.fullmatch(r"K:TypeCycling:(Island|Forest|Mountain|Plains|Swamp|Basic):([12])", keyword)
    if draw:
        if draw[1] == "PayLife<2>":
            cost, heading = "Pay 2 life", "Cycling—Pay 2 life."
        else:
            cost = "".join("{" + symbol + "}" for symbol in draw[1].split())
            heading = "Cycling " + cost
        effect = "Draw a card."
    elif find:
        kind, amount = find.groups()
        cost = "{" + amount + "}"
        heading = ("Basic land" if kind == "Basic" else kind) + "cycling " + cost
        noun = {"Island": "an Island", "Basic": "a basic land"}.get(kind, "a " + kind)
        effect = f"Search your library for {noun} card, reveal it, put it into your hand, then shuffle."
    else:
        return False
    rules = lines[-1][7:].split("\\n")
    if rules.pop() not in (heading, f"{heading} ({cost}, Discard this card: {effect})"):
        return False
    base = lines[:-2] + ["Oracle:" + "\\n".join(rules)]
    if any(s.startswith(("T:", "K:Cycling:", "K:TypeCycling:")) for s in base):
        return False
    if "K:Landwalk:Swamp" in base:
        return base[1:5] == ["ManaCost:3 B B", "Types:Creature Wraith", "PT:3/4", "K:Landwalk:Swamp"] and base[5:] == [
            "Oracle:Swampwalk (This creature can't be blocked as long as defending player controls a Swamp.)"]
    if base[2] in ("Types:Instant", "Types:Sorcery"):
        return safe_spell(base) and not any(x in base[3] for x in ("All ", "Origin$"))
    return safe_family("\n".join(base))


# Only one group of non-mana picks at a time. Validate both the cost
# expression and its printed rule, leaving SA to decide what can be paid.
CAST_PICKS = {
    "Sac<1/Creature>": ("sacrifice a creature", "牺牲一个生物"),
    "Sac<2/Creature>": ("sacrifice two creatures", "牺牲两个生物"),
    "Sac<1/Artifact>": ("sacrifice an artifact", "牺牲一个神器"),
    "Sac<1/Land>": ("sacrifice a land", "牺牲一块地"),
    "Sac<1/Mountain>": ("sacrifice a Mountain", "牺牲一座山脉"),
    "Sac<2/Mountain>": ("sacrifice two Mountains", "牺牲两座山脉"),
    "Sac<1/Permanent.Blue/blue permanent>": ("sacrifice a blue permanent", "牺牲一个蓝色永久物"),
    "Sac<1/Creature.nonToken+Blue/nontoken blue creature>": ("sacrifice a nontoken blue creature", "牺牲一个非衍生物的蓝色生物"),
    "Sac<1/Artifact;Creature/artifact or creature>": ("sacrifice an artifact or creature", "牺牲一个神器或生物"),
    "Sac<1/Creature;Enchantment/creature or enchantment>": ("sacrifice a creature or enchantment", "牺牲一个生物或结界"),
    "Discard<1/Card>": ("discard a card", "弃一张牌"),
    "Discard<2/Card>": ("discard two cards", "弃两张牌"),
    "Discard<1/Plains>": ("discard a Plains card", "弃一张平原牌"),
    "Return<1/Island>": ("return an Island you control to its owner's hand", "将一座由你操控的海岛移回其拥有者手上"),
    "Return<2/Island>": ("return two Islands you control to their owner's hand", "将两座由你操控的海岛移回其拥有者手上"),
    "Return<3/Island>": ("return three Islands you control to their owner's hand", "将三座由你操控的海岛移回其拥有者手上"),
    "Return<1/Land>": ("return a land you control to its owner's hand", "将一块由你操控的地移回其拥有者手上"),
    "Return<1/Creature>": ("return a creature you control to its owner's hand", "将一个由你操控的生物移回其拥有者手上"),
    "Return<1/Permanent/permanent you control>": ("return a permanent you control to its owner's hand", "将一个由你操控的永久物移回其拥有者手上"),
    "ExileFromHand<1/Card.Blue+Other>": ("exile a blue card from your hand", "从手上放逐一张蓝色牌"),
    "PayLife<1> ExileFromHand<1/Card.Blue+Other>": ("pay 1 life and exile a blue card from your hand", "支付1点生命并从手上放逐一张蓝色牌"),
}


def cast_cost(lines):
    if len(lines) not in (5, 6) or lines[2] not in ("Types:Instant", "Types:Sorcery"):
        return None
    action = lines[-2]
    if not action.startswith("A:SP$ ") or not lines[-1].startswith("Oracle:"):
        return None
    rule, sep, effect = lines[-1][7:].partition("\\n")
    if not sep:
        return None
    alt, condition = False, ""
    if len(lines) == 5:
        match = re.search(r" \| Cost\$ ([^|]+) \| ", action)
        if not match:
            return None
        cost = match[1].removeprefix(lines[1][9:] + " ")
        action = action.replace(match[0], " | ", 1)
    else:
        static = lines[3].split(" | ")
        if any("$ " not in item for item in static):
            return None
        fields = dict(item.split("$ ", 1) for item in static)
        if len(fields) != len(static) or fields.pop("Description", "") != rule:
            return None
        cost = fields.pop("Cost", "")
        if fields.pop("EffectZone", "") != "All":
            return None
        alt = fields.get("S:Mode") == "AlternativeCost"
        if alt:
            if fields.get("OpponentTurn") == "True":
                del fields["OpponentTurn"]
                condition = "If it's not your turn, "
            if fields not in ({"S:Mode": "AlternativeCost", "ValidSA": "Spell.Self"},
                              {"S:Mode": "AlternativeCost", "ValidCard": "Card.Self", "ValidSA": "Spell"}):
                return None
        elif fields != {"S:Mode": "RaiseCost", "ValidCard": "Card.Self", "Type": "Spell"}:
            return None
    if cost not in CAST_PICKS or not safe_spell(lines[:3] + [action, "Oracle:" + effect]):
        return None
    english, display = CAST_PICKS[cost]
    if alt:
        expected = condition + ("you" if condition else "You") + " may " + english + " rather than pay this spell's mana cost."
    else:
        expected = "As an additional cost to cast this spell, " + english + "."
    return (alt, display) if rule == expected else None


def safe_dig(lines):
    """Only private, unfiltered picks into hand with a known destination for every remainder."""
    if len(lines) == 10 and lines[0] == "Name:Flow State":
        rule = ("Look at the top three cards of your library. Put one of them into your hand and the rest "
                "on the bottom of your library in any order. If there is an instant card and a sorcery card "
                "in your graveyard, instead put two of them into your hand and the rest on the bottom of your library in any order.")
        return lines[1:] == [
            "ManaCost:1 U", "Types:Sorcery",
            "A:SP$ Branch | BranchConditionSVar$ HasInst | BranchConditionSVarCompare$ GE1 | TrueSubAbility$ DBCheckSorc | FalseSubAbility$ DBOne | SpellDescription$ " + rule,
            "SVar:HasInst:Count$ValidGraveyard Instant.YouOwn",
            "SVar:DBCheckSorc:DB$ Branch | BranchConditionSVar$ HasSorc | BranchConditionSVarCompare$ GE1 | TrueSubAbility$ DBTwo | FalseSubAbility$ DBOne",
            "SVar:HasSorc:Count$ValidGraveyard Sorcery.YouOwn",
            "SVar:DBOne:DB$ Dig | DigNum$ 3 | ChangeNum$ 1 | DestinationZone$ Hand | DestinationZone2$ Library | LibraryPosition2$ -1",
            "SVar:DBTwo:DB$ Dig | DigNum$ 3 | ChangeNum$ 2 | DestinationZone$ Hand | DestinationZone2$ Library | LibraryPosition2$ -1",
            "Oracle:" + rule]
    if len(lines) != 5:
        return False
    match = re.fullmatch(r"A:SP\$ Dig \| DigNum\$ ([2-7]) \| ChangeNum\$ ([12]) \| DestinationZone\$ Hand \| "
                         r"DestinationZone2\$ (Library(?: \| LibraryPosition2\$ -1)?|Graveyard) \| SpellDescription\$ (.+)", lines[3])
    if not match:
        return False
    n, k, dest, text = match.groups()
    words = ("", "one", "two", "three", "four", "five", "six", "seven")
    if int(n) <= int(k) or lines[4] != "Oracle:" + text:
        return False
    left = int(n) - int(k)
    rest = "the other" if left == 1 else "the rest"
    location = ("into your graveyard" if dest == "Graveyard" else
                "on the bottom of your library" + (" in any order" if left > 1 else ""))
    return text.replace("of those cards", "of them") == (
        f"Look at the top {words[int(n)]} cards of your library. Put {words[int(k)]} of them into your hand and {rest} {location}.")


def static_script(text):
    # SA b49fb2d only applies rule 305.7 when RemoveLandTypes is explicit.
    # All three setters use that layer, never a separate layer-6 ability wipe.
    name = text.partition("\n")[0]
    if name == "Name:Harbinger of the Seas":
        return text.replace("Land.nonBasic | AddType$ Island |", "Land.nonBasic | RemoveLandTypes$ True | AddType$ Island |")
    if name == "Name:Magus of the Moon":
        return text.replace("Land.nonBasic | RemoveAllAbilities$ True | RemoveLandTypes$", "Land.nonBasic | RemoveLandTypes$")
    return text


def creature_anthem(lines):
    """Unconditional battlefield modifiers only. Check the entire printed scope and delta."""
    creature = re.fullmatch(r"Types:(?:Legendary |Artifact )?Creature [A-Za-z -]+", lines[2])
    if creature:
        if len(lines) != 6 or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
            return False
    elif len(lines) != 5 or lines[2] not in ("Types:Enchantment", "Types:Legendary Enchantment", "Types:Artifact"):
        return False
    match = re.fullmatch(
        r"S:Mode\$ Continuous \| Affected\$ Creature(?:\.([A-Za-z+]+))? \| AddPower\$ (-?[1-3])"
        r"(?: \| AddToughness\$ (-?[1-3]))? \| Description\$ (.+)", lines[-2])
    if not match:
        return False
    scope, power, toughness, description = match.groups()
    subjects = {
        "": "All creatures", "YouCtrl": "Creatures you control", "OppCtrl": "Creatures your opponents control",
        "Other": "Other creatures", "Other+YouCtrl": "Other creatures you control",
        "YouCtrl+Other": "Other creatures you control", "Artifact+YouCtrl": "Artifact creatures you control",
        "Artifact+Other+YouCtrl": "Other artifact creatures you control", "White": "White creatures",
        "Black": "Black creatures", "Black+Other": "Other black creatures",
        "White+YouCtrl": "White creatures you control", "Green+YouCtrl": "Green creatures you control",
        "Green+Other+YouCtrl": "Other green creatures you control", "MultiColor+YouCtrl": "Multicolored creatures you control",
        "Legendary+YouCtrl": "Legendary creatures you control", "YouCtrl+withFlying": "Creatures you control with flying",
        "withFlying": "Creatures with flying", "Sliver": "All Sliver creatures",
        "Sliver+YouCtrl": "Sliver creatures you control", "Dragon+YouCtrl": "Dragon creatures you control",
        "Elf+YouCtrl": "Elves you control", "Soldier+Other+YouCtrl": "Other Soldier creatures you control",
        "Kithkin+Other+YouCtrl": "Other Kithkin creatures you control",
        "Warrior+Other+YouCtrl": "Other Warrior creatures you control",
        "token": "Creature tokens", "token+YouCtrl": "Creature tokens you control",
    }
    subject = subjects.get(scope or "")
    if scope == "Warrior+Other+YouCtrl" and description.startswith("Other Warriors "):
        subject = "Other Warriors you control"
    defense = f"{int(toughness):+}" if toughness else ("-0" if int(power) < 0 else "+0")
    return (subject is not None and description == f"{subject} get {int(power):+}/{defense}."
            and lines[-1] == "Oracle:" + description)


def continuous_keywords(lines):
    """One unconditional grant. Match the controller, type and printed keyword list."""
    if lines[2] == "Types:Enchantment":
        if len(lines) != 5:
            return False
    elif (len(lines) != 6 or not re.fullmatch(r"Types:(?:Legendary |Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2])
          or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])):
        return False
    match = re.fullmatch(
        r"S:Mode\$ Continuous \| Affected\$ Creature(?:\.([A-Za-z+]+))? \| AddKeyword\$ ([A-Za-z &]+)"
        r" \| Description\$ (.+)", lines[-2])
    if not match:
        return False
    scope, grant, description = match.groups()
    subject = {
        None: "All creatures", "YouCtrl": "Creatures you control",
        "Sliver": "All Sliver creatures", "Sliver+YouCtrl": "Sliver creatures you control",
        "Cleric": "Cleric creatures", "Artifact+YouCtrl": "Artifact creatures you control",
        "Green+YouCtrl": "Green creatures you control", "Red+YouCtrl": "Red creatures you control",
    }.get(scope)
    if not subject or grant not in {
            "Flying", "Haste", "Vigilance", "First Strike", "Double Strike", "Reach", "Trample",
            "Indestructible", "Deathtouch", "Menace", "Horsemanship", "Fear", "Double Strike & Lifelink"}:
        return False
    expected = f"{subject} have {grant.lower().replace(' & ', ' and ')}."
    return (description == expected and
            re.fullmatch(re.escape("Oracle:" + expected) + r"(?: \([^()\\]*\))?", lines[-1]) is not None)


def safe_static(lines):
    """Only the reviewed global restrictions and land setters. Check the entire effect."""
    name = lines[0][5:]
    if not lines[-1].startswith("Oracle:"):
        return False
    body = lines[3:-1]
    if lines[2].startswith(("Types:Creature ", "Types:Enchantment Creature ")):
        if not body or not re.fullmatch(r"PT:\d+/[1-9]\d*", body[0]):
            return False
        body = body[1:]
    elif lines[2] not in ("Types:Artifact", "Types:Enchantment"):
        return False
    oracle = lines[-1][7:]
    if name in ("Blood Moon", "Magus of the Moon", "Harbinger of the Seas"):
        kind = "Island" if name == "Harbinger of the Seas" else "Mountain"
        rule = f"Nonbasic lands are {kind}s."
        return oracle == rule and body == [
            f"S:Mode$ Continuous | Affected$ Land.nonBasic | RemoveLandTypes$ True | AddType$ {kind} | Description$ {rule}"]
    if name in ("Torpor Orb", "Tocatli Honor Guard", "Hushwing Gryff", "Doorkeeper Thrull", "Hushbringer"):
        artifact = name == "Doorkeeper Thrull"
        death = name == "Hushbringer"
        rule = ("Artifacts and creatures" if artifact else "Creatures") + " entering"
        rule += (" or dying" if death else "") + " don't cause abilities to trigger."
        cause = "ValidCause$ " + ("Artifact,Creature" if artifact else "Creature")
        modes = "ValidMode$ ChangesZone,ChangesZoneAll"
        fields = (modes, cause) if artifact or name == "Torpor Orb" else (cause, modes)
        trigger = "S:Mode$ DisableTriggers | " + " | ".join(fields) + " | "
        expected = [trigger + "Destination$ Battlefield | Description$ " + rule]
        if death:
            expected = ["K:Flying", "K:Lifelink", *expected, trigger +
                        "Origin$ Battlefield | Destination$ Graveyard | Secondary$ True | Description$ " + rule]
            rule = "Flying, lifelink\\n" + rule
        elif artifact or name == "Hushwing Gryff":
            expected = ["K:Flash", "K:Flying", *expected]
            rule = "Flash\\nFlying\\n" + rule
        return body == expected and oracle == rule
    if name == "Cursed Totem":
        rule = "Activated abilities of creatures can't be activated."
        return oracle == rule and body == [
            "S:Mode$ CantBeActivated | ValidCard$ Creature | ValidSA$ Activated | Description$ " + rule]
    if name in ("High Noon", "Eidolon of Rhetoric", "Rule of Law", "Arcane Laboratory", "Deafening Silence"):
        silence = name == "Deafening Silence"
        valid = "Card.nonCreature" if silence else "Card"
        rule = "Each player can't cast more than one " + ("noncreature " if silence else "") + "spell each turn."
        expected = [f"S:Mode$ CantBeCast | ValidCard$ {valid} | Caster$ Player | NumLimitEachTurn$ 1 | Description$ {rule}"]
        if name == "High Noon":
            expected.append("A:AB$ DealDamage | Cost$ 4 R Sac<1/CARDNAME> | ValidTgts$ Any | NumDmg$ 5 | SpellDescription$ It deals 5 damage to any target.")
            rule += "\\n{4}{R}, Sacrifice this enchantment: It deals 5 damage to any target."
        return body == expected and oracle == rule
    return False


def safe_variable_spell(lines):
    if lines[0] == "Name:Prismatic Ending":
        rule = ("Converge — Exile target nonland permanent if its mana value is less than or equal "
                "to the number of colors of mana spent to cast this spell.")
        return lines[1:] == ["ManaCost:X W", "Types:Sorcery",
            "A:SP$ ChangeZone | ValidTgts$ Permanent.nonLand | TgtPrompt$ Select target nonland permanent"
            " | Origin$ Battlefield | Destination$ Exile | ConditionDefined$ Targeted"
            " | ConditionPresent$ Permanent.nonLand+cmcLEY | ConditionCompare$ EQ1 | SpellDescription$ " + rule,
            "SVar:X:Count$xPaid", "SVar:Y:Count$Converge", "Oracle:" + rule]
    if lines[0] == "Name:Wrath of the Skies":
        rule = ("You get X {E} (energy counters), then you may pay any amount of {E}. Destroy each "
                "artifact, creature, and enchantment with mana value less than or equal to the amount of {E} paid this way.")
        return lines[1:] == ["ManaCost:X W W", "Types:Sorcery",
            "A:SP$ PutCounter | Defined$ You | CounterType$ ENERGY | CounterNum$ X"
            " | SubAbility$ DBChooseEnergy | SpellDescription$ " + rule, "SVar:X:Count$xPaid",
            "SVar:DBChooseEnergy:DB$ ChooseNumber | Max$ MaxEnergy | ListTitle$ amount of energy to pay | SubAbility$ DBPay",
            "SVar:DBPay:DB$ DestroyAll | ValidCards$ Artifact.cmcLEY,Creature.cmcLEY,Enchantment.cmcLEY"
            " | UnlessCost$ PayEnergy<Y> | UnlessPayer$ You | UnlessSwitched$ True",
            "SVar:MaxEnergy:Count$YourCountersEnergy", "SVar:Y:Count$ChosenNumber", "Oracle:" + rule]
    if (len(lines) != 6 or not re.fullmatch(r"ManaCost:X (?:[1-9] )?[WUBRG](?: [WUBRG])*", lines[1])
            or lines[2] not in ("Types:Sorcery", "Types:Instant") or lines[4] != "SVar:X:Count$xPaid"):
        return False
    name = lines[0][5:]
    action, sep, rule = lines[3].partition(" | SpellDescription$ ")
    if not sep or "Oracle:" + rule.replace("CARDNAME", name) != lines[5]:
        return False
    simple = {
        "Draw | NumCards$ X": "Draw X cards.",
        "Draw | Defined$ Player | NumCards$ X": "Each player draws X cards.",
        "Draw | ValidTgts$ Player | NumCards$ X": "Target player draws X cards.",
        "Draw | ValidTgts$ Player | TgtPrompt$ Select target player | NumCards$ X": "Target player draws X cards.",
        "DealDamage | ValidTgts$ Any | NumDmg$ X": name + " deals X damage to any target.",
        "DealDamage | ValidTgts$ Creature | NumDmg$ X": name + " deals X damage to target creature.",
    }
    if not action.startswith("A:SP$ "):
        return False
    if action[6:] in simple:
        return lines[5] == "Oracle:" + simple[action[6:]]
    # One DamageAll node. No divided damage, modes or optional targets.
    fields = action.split(" | ")
    if fields[0] != "A:SP$ DamageAll" or len(fields) != len(set(fields)):
        return False
    for kind, noun in (("Creature", "creature"), ("Creature.withFlying", "creature with flying"),
                       ("Creature.withoutFlying", "creature without flying"), ("Creature.nonArtifact", "nonartifact creature"),
                       ("Creature.withHorsemanship", "creature with horsemanship"),
                       ("Creature.withoutHorsemanship", "creature without horsemanship"),
                       ("Creature.withoutFlying,Planeswalker", "creature without flying and each planeswalker")):
        extra = " and each player" if "ValidPlayers$ Player" in fields else ""
        if set(fields[1:]) == {"NumDmg$ X", "ValidCards$ " + kind} | ({"ValidPlayers$ Player"} if extra else set()):
            return lines[5] == f"Oracle:{name} deals X damage to each {noun}{extra}."
    return False


TAP_TO_PAY = {
    "Convoke": "Convoke (Your creatures can help cast this spell. Each creature you tap while casting this spell pays for {1} or one mana of that creature's color.)",
    "Improvise": "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)",
}


def tap_payment_base(text):
    """Check the printed payment keyword separately. Never strip it from the runtime script."""
    lines = text.strip().splitlines()
    if (len(lines) < 6 or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]\d?|[WUBRG])(?: [WUBRG])*", lines[1])):
        return
    tags = [line[2:] for line in lines if line.startswith("K:") and line[2:] in TAP_TO_PAY]
    if len(tags) != 1:
        return
    tag = tags[0]
    oracle = lines[-1][7:].split("\\n")
    if oracle[0] not in (tag, TAP_TO_PAY[tag]):
        return
    lines.remove("K:" + tag)
    lines[-1] = "Oracle:" + "\\n".join(oracle[1:])
    # Each selected object pays one unit. No other cost pickers or alternate ways.
    if any(s.startswith(("K:", "AlternateMode:")) and s[2:] not in COMBAT_KEYWORDS for s in lines):
        return
    if any(s.startswith("A:SP$") and " | Cost$ " in s for s in lines):
        return
    return "\n".join(lines)


def safe_delve(lines):
    reminder = "Delve (Each card you exile from your graveyard while casting this spell pays for {1}.)"
    if lines[0] == "Name:Murktide Regent":
        enters = "This creature enters with a +1/+1 counter on it for each instant and sorcery card exiled with it."
        grows = "Whenever an instant or sorcery card leaves your graveyard, put a +1/+1 counter on this creature."
        return lines[1:] == ["ManaCost:5 U U", "Types:Creature Dragon", "PT:3/3", "K:Delve", "K:Flying",
            "K:etbCounter:P1P1:X:no Condition:" + enters,
            "SVar:X:Count$ValidExile Instant.ExiledWithSource,Sorcery.ExiledWithSource",
            "T:Mode$ ChangesZone | Origin$ Graveyard | ValidCard$ Instant.YouOwn,Sorcery.YouOwn"
            " | TriggerZones$ Battlefield | Execute$ TrigCounter | TriggerDescription$ " + grows,
            "SVar:TrigCounter:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1",
            "Oracle:" + "\\n".join([reminder, "Flying", enters, grows])]
    if (len(lines) < 6 or lines.count("K:Delve") != 1 or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:[1-9] [WUBRG](?: [WUBRG])*", lines[1])):
        return False
    oracle = lines[-1][7:].split("\\n")
    if reminder not in oracle:
        return False
    oracle.remove(reminder)
    base = [s for s in lines[:-1] if s != "K:Delve"] + ["Oracle:" + "\\n".join(oracle)]
    if lines[2] in ("Types:Instant", "Types:Sorcery"):
        return len(base) == 5 and (safe_dig(base) or (
            base[3].startswith(("A:SP$ Draw ", "A:SP$ Pump ", "A:SP$ Destroy ")) and safe_spell(base)))
    return (lines[2].startswith("Types:Creature ") and all(l.startswith("K:") for l in base[4:-1])
            and safe_family("\n".join(base)))


def bounce_land(lines):
    """A mandatory, non-targeted return on resolution and one fixed two-mana tap."""
    if len(lines) != 9 or lines[1:3] != ["ManaCost:no cost", "Types:Land"]:
        return False
    entering = "This land enters tapped."
    effect = "When this land enters, return a land you control to its owner's hand."
    replacement = "R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | "
    if not any(lines[3:5] == [replacement + change + " | Description$ " + entering,
                               f"SVar:{name}:DB$ Tap | Defined$ Self | ETB$ True"]
               for name, change in (("ETBTapped", "ReplacementResult$ Updated | ReplaceWith$ ETBTapped"),
                                    ("LandTapped", "ReplaceWith$ LandTapped | ReplacementResult$ Updated"))):
        return False
    if lines[5] != ("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self"
                    " | Execute$ TrigBounce | TriggerDescription$ " + effect):
        return False
    op, *fields = lines[6].split(" | ")
    required = {"Origin$ Battlefield", "Destination$ Hand", "ChangeType$ Land.YouCtrl",
                "Hidden$ True", "Mandatory$ True"}
    if (op != "SVar:TrigBounce:DB$ ChangeZone" or len(set(fields)) != len(fields)
            or not required <= set(fields) <= required | {"Chooser$ You", "ChangeNum$ 1"}):
        return False
    prefix = "A:AB$ Mana | Cost$ T | Produced$ "
    if lines[7] == prefix + "C | Amount$ 2 | SpellDescription$ Add {C}{C}.":
        symbols = "{C}{C}"
    else:
        pair = re.fullmatch(re.escape(prefix) + r"([WUBRG]) ([WUBRG]) \| SpellDescription\$ Add \{\1\}\{\2\}\.", lines[7])
        if not pair or pair[1] == pair[2]:
            return False
        symbols = "{" + pair[1] + "}{" + pair[2] + "}"
    return lines[8] == "Oracle:" + entering + r"\n" + effect + r"\n{T}: Add " + symbols + "."


AFFINITY_NOUNS = {
    "Artifact": "artifacts", "Creature": "creatures", "Enchantment": "enchantments",
    "Equipment": "Equipment", "Outlaw": "outlaws", "Citizen": "Citizens", "Town": "Towns",
    "Plains": "Plains", "Island": "Islands", "Swamp": "Swamps", "Mountain": "Mountains",
    "Forest": "Forests",
}

HYBRID = frozenset("WU WB UB UR BR BG RG RW GW GU".split())


def hybrid_creature(lines):
    if (not lines[2].startswith(("Types:Creature ", "Types:Artifact Creature "))
            or len(lines) > 4 and not lines[-1].startswith("Oracle:")
            or not all(s.startswith("K:") for s in lines[4:-1])):
        return False
    cost = lines[1].removeprefix("ManaCost:").split()
    if not lines[1].startswith("ManaCost:") or not HYBRID.intersection(cost):
        return False
    # Validate the remaining printed characteristics through the existing
    # creature checks. The worker receives the unchanged hybrid script.
    normalized = "ManaCost:" + " ".join(x[0] if x in HYBRID else x for x in cost)
    return safe_family("\n".join([lines[0], normalized, *lines[2:]]))


def affinity_family(lines):
    """Only a single printed discount on an otherwise verified spell."""
    creature = "Creature" in lines[2].split(":", 1)[-1].split()
    i = 4 if creature else 3
    if len(lines) < i + 2 or not lines[i].startswith("K:Affinity:") or not lines[-1].startswith("Oracle:"):
        return False
    selector, separator, display = lines[i].removeprefix("K:Affinity:").partition(":")
    noun = AFFINITY_NOUNS.get(selector)
    if not noun or (separator and display != noun):
        return False
    printed, _, rest = lines[-1][7:].partition("\\n")
    if re.sub(r" \([^()]*\)$", "", printed) != "Affinity for " + noun:
        return False
    more = lines[i+1:-1]
    if creature:
        if any(not k.startswith("K:") or k[2:] not in COMBAT_KEYWORDS | {"Fear"} for k in more):
            return False
        if len(set(more)) != len(more):
            return False
    elif lines[2] != "Types:Sorcery" or len(more) != 1 or not more[0].startswith("A:SP$ Draw | NumCards$ "):
        return False
    return safe_family("\n".join(lines[:i] + more + ["Oracle:" + rest]))


def safe_family(text):
    """Accept only complete, known script shapes. More actions require a new decision audit."""
    lines = [x for x in text.splitlines() if x]
    if not lines or not lines[0].startswith("Name:"):
        return False
    name = lines[0][5:]
    if lines[1:3] == ["ManaCost:no cost", "Types:Land"] and bounce_land(lines):
        return True
    if name in ("Mox Opal", "Temple of the False God") or name.endswith(" Verge"):
        return conditional_mana(lines)
    if name == "Teferi, Hero of Dominaria":
        delay = "At the beginning of the next end step, untap up to two lands."
        plus = "Draw a card. " + delay
        tuck = "Put target nonland permanent into its owner's library third from the top."
        trigger = "Whenever you draw a card, exile target permanent an opponent controls."
        ultimate = 'You get an emblem with "' + trigger + '"'
        return lines[1:] == ["ManaCost:3 W U", "Types:Legendary Planeswalker Teferi", "Loyalty:4",
            "A:AB$ Draw | Cost$ AddCounter<1/LOYALTY> | Planeswalker$ True | Defined$ You | NumCards$ 1 | SubAbility$ DBDelay | SpellDescription$ " + plus,
            "SVar:DBDelay:DB$ DelayedTrigger | Mode$ Phase | Phase$ End of Turn | Execute$ TrigUntap | TriggerDescription$ " + delay,
            "SVar:TrigUntap:DB$ Untap | UntapUpTo$ True | UntapType$ Land | Amount$ 2 | Defined$ You",
            "A:AB$ ChangeZone | Cost$ SubCounter<3/LOYALTY> | Planeswalker$ True | ValidTgts$ Permanent.nonLand | TgtPrompt$ Select target nonland permanent | Origin$ Battlefield | Destination$ Library | LibraryPosition$ 2 | SpellDescription$ " + tuck,
            "A:AB$ Effect | Cost$ SubCounter<8/LOYALTY> | Planeswalker$ True | Ultimate$ True | Name$ Emblem — Teferi, Hero of Dominaria | Triggers$ TrigEmblem | Duration$ Permanent | SpellDescription$ " + ultimate,
            "SVar:TrigEmblem:Mode$ Drawn | ValidCard$ Card.YouCtrl | TriggerZones$ Command | Execute$ TrigExile | TriggerDescription$ " + trigger,
            "SVar:TrigExile:DB$ ChangeZone | ValidTgts$ Permanent.OppCtrl | TgtPrompt$ Select target permanent an opponent controls | Origin$ Battlefield | Destination$ Exile",
            "Oracle:[+1]: " + plus + "\\n[−3]: " + tuck + "\\n[−8]: " + ultimate]
    if name == "Teferi, Time Raveler":
        restrict = "Each opponent can cast spells only any time they could cast a sorcery."
        flash = "Until your next turn, you may cast sorcery spells as though they had flash."
        bounce = "Return up to one target artifact, creature, or enchantment to its owner's hand. Draw a card."
        return lines[1:] == ["ManaCost:1 W U", "Types:Legendary Planeswalker Teferi", "Loyalty:4",
            "S:Mode$ CantBeCast | ValidCard$ Card | Caster$ Opponent | OnlySorcerySpeed$ True | Description$ " + restrict,
            "A:AB$ Effect | Cost$ AddCounter<1/LOYALTY> | Planeswalker$ True | StaticAbilities$ STFlash | Duration$ UntilYourNextTurn | SpellDescription$ " + flash,
            "SVar:STFlash:Mode$ CastWithFlash | ValidCard$ Sorcery | ValidSA$ Spell | Caster$ You | EffectZone$ Command | Description$ You may cast sorcery spells as though they had flash.",
            "A:AB$ ChangeZone | Cost$ SubCounter<3/LOYALTY> | Planeswalker$ True | ValidTgts$ Artifact,Creature,Enchantment | TargetMin$ 0 | TargetMax$ 1 | TgtPrompt$ Select up to one target artifact, creature, or enchantment | Origin$ Battlefield | Destination$ Hand | SubAbility$ DBDraw | SpellDescription$ " + bounce,
            "SVar:DBDraw:DB$ Draw | Defined$ You | NumCards$ 1",
            "Oracle:" + restrict + "\\n[+1]: " + flash + "\\n[−3]: " + bounce]
    if name == "Ghost Vacuum":
        exile = "Exile target card from a graveyard."
        release = ("Put each creature card exiled with this artifact onto the battlefield under your control "
                   "with a flying counter on it. Each of them is a 1/1 Spirit in addition to its other types. "
                   "Activate only as a sorcery.")
        return lines[1:] == ["ManaCost:1", "Types:Artifact",
            "A:AB$ ChangeZone | Cost$ T | ValidTgts$ Card | TgtZone$ Graveyard | TgtPrompt$ Select target card in a graveyard | Origin$ Graveyard | Destination$ Exile | SpellDescription$ " + exile,
            "A:AB$ ChangeZoneAll | Cost$ 6 T Sac<1/CARDNAME> | ChangeType$ Creature.ExiledWithSource | Origin$ Exile | Destination$ Battlefield | GainControl$ True | WithCountersType$ FLYING | WithCountersAmount$ 1 | RememberChanged$ True | SorcerySpeed$ True | SubAbility$ DBAnimate | SpellDescription$ " + release,
            "SVar:DBAnimate:DB$ Animate | Defined$ Remembered | Power$ 1 | Toughness$ 1 | Types$ Spirit | Duration$ Permanent | SubAbility$ DBCleanup",
            "SVar:DBCleanup:DB$ Cleanup | ClearRemembered$ True",
            "Oracle:{T}: " + exile + "\\n{6}, {T}, Sacrifice this artifact: " + release]
    # Only single-slot counters. Activated/triggered abilities have their own
    # stack objects, distinct from the physical source card.
    if name in ("Consign to Memory", "Stifle", "Disallow"):
        prefix = "A:SP$ Counter | TargetType$ "
        if name == "Consign to Memory":
            rule = "Counter target triggered ability or colorless spell."
            return lines[1:] == ["ManaCost:U", "Types:Instant", "K:Replicate:1",
                prefix + "Spell.Colorless,Triggered | ValidTgts$ Card,Emblem | SpellDescription$ " + rule,
                "Oracle:Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\\n" + rule]
        if name == "Stifle":
            cost, kinds, rule = "U", "Activated,Triggered | ValidTgts$ Card", "Counter target activated or triggered ability."
        else:
            cost, kinds, rule = ("1 U U", "Spell,Activated,Triggered | ValidTgts$ Card | TgtPrompt$ Select target spell, activated ability, or triggered ability",
                                 "Counter target spell, activated ability, or triggered ability.")
        return lines[1:] == ["ManaCost:" + cost, "Types:Instant", prefix + kinds + " | SpellDescription$ " + rule,
                             "Oracle:" + rule + " (Mana abilities can't be targeted.)"]
    if "K:Delve" in lines:
        return safe_delve(lines)
    if any(x.startswith(("K:Cycling:", "K:TypeCycling:")) for x in lines):
        return safe_cycling(lines)
    if "Origin$ Library" in text:
        return safe_land_search(lines)
    if name in BASICS:
        return lines[1:3] == ["ManaCost:no cost", "Types:Basic Land " + name] and all(
            line.startswith("Oracle:") for line in lines[3:])
    if len(lines) >= 4 and lines[2].startswith("Types:") and lines[1] == "ManaCost:no cost":
        return safe_mana(lines)
    if (len(lines) == 5 and lines[1:3] == ["ManaCost:0", "Types:Artifact"]
            and re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ [WUBRG] \| SpellDescription\$ .+", lines[3])):
        return safe_mana(lines)
    if len(lines) > 1 and lines[1].startswith("ManaCost:X "):
        return safe_variable_spell(lines)
    zero_artifact = (len(lines) >= 4 and lines[1] == "ManaCost:0"
                     and lines[2].startswith("Types:Artifact Creature ")
                     and all(s.startswith(("K:", "Oracle:")) for s in lines[4:]))
    if len(lines) < 4:
        return False
    if not zero_artifact and not re.fullmatch(r"ManaCost:(?:[1-9][0-9]?|[WUBRG])(?: [WUBRG])*", lines[1]):
        return hybrid_creature(lines)
    if len(lines) >= 6 and lines[4] == "K:Changeling":
        if (not lines[2].startswith(("Types:Creature ", "Types:Legendary Creature ", "Types:Artifact Creature "))
                or any(s.removeprefix("K:") not in COMBAT_KEYWORDS or not s.startswith("K:") for s in lines[5:-1])):
            return False
        printed, _, rest = lines[-1].partition("\\n")
        if printed not in ("Oracle:Changeling (This card is every creature type.)",
                            f"Oracle:{name} is every creature type (even if this card isn't on the battlefield)."):
            return False
        return safe_family("\n".join(lines[:4] + lines[5:-1] + ["Oracle:" + rest]))
    if any(s.startswith("K:Affinity:") for s in lines):
        return affinity_family(lines)
    if lines[2] in ("Types:Instant", "Types:Sorcery"):
        if len(lines) == 5 and lines[3].startswith("A:SP$ Mana | "):
            # Only unconditional, unrestricted mana. Splice, sacrifice, variable
            # quantities and "spend only on..." need their own decisions.
            ritual = re.fullmatch(
                r"A:SP\$ Mana \| Produced\$ ([WUBRG](?: [WUBRG]){0,4})(?: \| Amount\$ ([1-5]))? \| SpellDescription\$ (.+)",
                lines[3])
            if not ritual:
                return False
            colors, count, desc = ritual.groups()
            if count and len(colors) > 1:
                return False
            units = colors.split() * int(count or 1)
            return (desc == "Add " + "".join("{" + unit + "}" for unit in units) + "."
                    and lines[4] == "Oracle:" + desc)
        if "SP$ Dig " in text or "DB$ Dig " in text:
            return safe_dig(lines)
        if name == "Tune the Narrative":
            rule = "Draw a card. You get {E}{E} (two energy counters)."
            return lines[1:] == ["ManaCost:U", "Types:Instant",
                "A:SP$ Draw | NumCards$ 1 | SubAbility$ DBEnergy | SpellDescription$ " + rule,
                "SVar:DBEnergy:DB$ PutCounter | Defined$ You | CounterType$ ENERGY | CounterNum$ 2",
                "Oracle:" + rule]
        if len(lines) == 6 and lines[3] == (
                "S:Mode$ ReduceCost | ValidCard$ Card.Self | ValidTarget$ Card.Blue | Type$ Spell | Amount$ 2"
                " | EffectZone$ All | Description$ This spell costs {2} less to cast if it targets a blue spell."):
            prefix = "Oracle:This spell costs {2} less to cast if it targets a blue spell.\\n"
            return (lines[1] == "ManaCost:2 U" and lines[4].startswith("A:SP$ Counter | ")
                    and lines[5].startswith(prefix)
                    and safe_spell(lines[:3] + [lines[4], "Oracle:" + lines[5][len(prefix):]]))
        if len(lines) == 6 and lines[3] == (
                "R:Event$ Counter | ValidCard$ Card.Self | ValidSA$ Spell | Layer$ CantHappen"
                " | ActiveZones$ Stack | Description$ This spell can't be countered."):
            prefix = "Oracle:This spell can't be countered.\\n"
            return (lines[4].startswith("A:SP$ DestroyAll | ") and lines[5].startswith(prefix)
                    and safe_spell(lines[:3] + [lines[4], "Oracle:" + lines[5][len(prefix):]]))
        return safe_arrange_spell(lines) or safe_cantrip(lines) or safe_spell(lines) or cast_cost(lines) is not None
    if (lines[2].startswith("Types:Legendary Creature ")
            and all(s.startswith(("K:", "Oracle:")) for s in lines[4:])):
        # Only reuse the printed keyword checks. The engine must still load
        # the original legendary type line for state-based actions.
        abilities = lines[4:]
        if abilities and abilities[-1].startswith("Oracle:"):
            abilities = abilities[:-1]
        elif abilities:
            return False
        if any(not s.startswith("K:") for s in abilities) or len(set(abilities)) != len(abilities):
            return False
        lines[2] = lines[2].replace("Types:Legendary Creature ", "Types:Creature ", 1)
    if evasion_creature(lines):
        return True
    if any(l.startswith("A:AB$ Mana ") for l in lines):
        return safe_mana(lines)
    if any(l.startswith("S:Mode$ ") for l in lines):
        return safe_static(lines) or creature_anthem(lines) or continuous_keywords(lines)
    if lines[2].startswith(("Types:Creature ", "Types:Artifact Creature ", "Types:Enchantment Creature ")):
        if not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
            return False
        noun, body = "creature", lines[4:]
    elif lines[2] in ("Types:Artifact", "Types:Enchantment"):
        noun, body = lines[2][6:].lower(), lines[3:]
    else:
        return False
    if len(body) >= 3 and safe_entry(body[-3], body[-2], noun):
        # Compare both the printed trigger and any preceding combat keywords.
        rule = body[-3].split(" | TriggerDescription$ ")[1]
        if not body[-1].startswith("Oracle:"):
            return False
        rules = body[-1][7:].split("\\n")
        printed_rule = rules.pop()
        if "DB$ Scry " in body[-2] or "DB$ Surveil " in body[-2]:
            printed_rule = arrangement_rule(printed_rule)
            rule = arrangement_rule(rule)
        if printed_rule != rule:
            return False
        body = body[:-3] + ["Oracle:" + " ".join(rules)]
    elif noun != "creature":
        return False
    # A rules paragraph with no corresponding keyword may signal an incomplete script.
    keywords = [s[2:] for s in body if s.startswith("K:")]
    if noun != "creature" and keywords:
        return False
    if set(keywords) - COMBAT_KEYWORDS:
        return False
    for line in body:
        if line.startswith("K:"):
            continue
        if not line.startswith("Oracle:"):
            return False
        rules = re.sub(r"\([^()]*\)", "", line[7:]).replace("\\n", " ")
        if sorted(re.findall(r"\w+", rules.lower())) != sorted(" ".join(keywords).lower().split()):
            return False
    return True


def duel_script(script):
    if script.startswith("Name:False Orders\n"):
        # The pinned script removes the blocker but stops before the optional
        # second block. Choosing an attacker on resolution is not targeting.
        marker = "UnblockCreaturesBlockedOnlyBy$ Targeted | SpellDescription$"
        if script.count(marker) != 1 or "SubAbility$" in script or script.count("\nOracle:") != 1:
            raise ValueError("Recheck False Orders block sequence")
        return script.replace(marker, "UnblockCreaturesBlockedOnlyBy$ Targeted | SubAbility$ DBChoose | SpellDescription$").replace(
            "\nOracle:", "\nSVar:DBChoose:DB$ ChooseCard | Choices$ Creature.attacking | MinAmount$ 0 | Amount$ 1 | SubAbility$ DBReblock"
            "\nSVar:DBReblock:DB$ Block | DefinedBlocker$ Targeted | DefinedAttacker$ ChosenCard\nOracle:")
    if script.startswith("Name:Adaptive Armorer\n"):
        # The Equipment is already on the battlefield when DBRefl runs.
        # Trigger on the remembered object now, before clearing the memory.
        delayed = ("SVar:DBRefl:DB$ DelayedTrigger | Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | "
                   "ValidCard$ Equipment.IsRemembered | Execute$ DBAttach | ThisTurn$ True | SubAbility$ DBCleanup")
        immediate = ("SVar:DBRefl:DB$ ImmediateTrigger | RememberObjects$ Remembered | "
                     "IsPresent$ Equipment.IsRemembered | Execute$ DBAttach | SubAbility$ DBCleanup")
        attach = "SVar:DBAttach:DB$ Attach | Object$ TriggeredCard |"
        if script.count(delayed) != 1 or script.count(attach) != 1:
            raise ValueError("Recheck Adaptive Armorer attachment")
        return script.replace(delayed, immediate).replace(attach, "SVar:DBAttach:DB$ Attach | Object$ TriggerRemembered |")
    # This restriction includes red sources controlled by the Firewalker's
    # controller. HexproofFrom would still allow their own red spells.
    if script.startswith("Name:Suq'Ata Firewalker\n"):
        shield = "\nK:Hexproof:Red\n"
        if script.count(shield) != 1:
            raise ValueError("Recheck Suq'Ata Firewalker targeting restriction")
        script = script.replace(shield, "\nS:Mode$ CantTarget | ValidTarget$ Card.Self | ValidSource$ Card.Red\n")
    # SA b49fb2d evaluates the player predicate on this static ability against
    # battlefield objects. Only in the two-seat worker is there one opponent.
    # Autumn's Veil restricts *both* players' spells. Hexproof:Spell only
    # applies to opposing sources, and ignores the spell/ability distinction.
    if script.startswith("Name:Autumn's Veil\n"):
        shield = ("SVar:STHex:Mode$ Continuous | Affected$ Creature.YouCtrl | "
                  "AddKeyword$ Hexproof:Spell.Blue,Spell.Black:blue or black spells | EffectZone$ Command")
        if script.count(shield) != 1:
            raise ValueError("Recheck Autumn's Veil targeting restriction")
        script = script.replace(shield, "SVar:STHex:Mode$ CantTarget | ValidCard$ Creature.YouCtrl | "
                                "ValidSource$ Card.Blue,Card.Black | ValidSA$ Spell | EffectZone$ Command")
    if script.startswith("Name:Blackbloom Rogue\n"):
        condition = "IsPresent$ Player.Opponent+HasCardsInGraveyard_Card_GE8 | PresentCompare$ GE1"
        if script.count(condition) != 1:
            raise ValueError("Recheck Blackbloom Rogue's graveyard threshold")
        script = script.replace(condition, "IsPresent$ Card.OppOwn | PresentZone$ Graveyard | PresentCompare$ GE8")
    return fixed_mana_amounts(script)


def fixed_mana_amounts(script):
    # SA reads "C C" as one unit plus a second effect. Its automatic payment
    # planner then taps a second source for {2} when another source is available.
    # Only combine repeated identical symbols of already validated tap abilities.
    def combine(match):
        symbols = match[2].split()
        if len(set(symbols)) != 1:
            return match[0]
        return f"{match[1]}{symbols[0]} | Amount$ {len(symbols)}"
    return re.sub(r"^(A:AB\$ Mana \| Cost\$ T \| Produced\$ )([WUBRGC](?: [WUBRGC]){1,3})(?= \| (?:SpellDescription|IsPresent)\$ )",
                  combine, script, flags=re.MULTILINE)


def mana_metadata(lines):
    # The family gate has already checked the exact costs, order and Oracle text.
    mana = [line for line in lines if line.startswith("A:AB$ Mana ")]
    draw, risk = "None", "None"
    paid = []
    if mana:
        for index, line in enumerate(mana):
            if "Cost$ T PayLife<1>" in line:
                paid.append(index)
            elif "SubAbility$" in line:
                ref = line.split("SubAbility$ ", 1)[1].split()[0]
                effect, = [v for v in lines if v.startswith(f"SVar:{ref}:")]
                skip = f"SVar:{ref}:DB$ Pump | Defined$ Self | KW$ HIDDEN This card doesn't untap during your next untap step."
                # Ether schedules a copy. It does not deal damage on activation.
                if effect.startswith(f"SVar:{ref}:DB$ DelayedTrigger | Mode$ SpellCast | ") and "Execute$ TrigCopy |" in effect:
                    continue
                if effect.startswith(f"SVar:{ref}:DB$ DelayedTrigger | Mode$ Phase | ") and (
                        "Execute$ DBDraw |" in effect or "Execute$ TrigBounce |" in effect or "Execute$ TrigSac |" in effect):
                    continue
                if effect in (skip, skip + " | Duration$ Permanent"):
                    continue
                if effect in (f"SVar:{ref}:DB$ GainLife | Defined$ You | LifeAmount$ X",
                              f"SVar:{ref}:DB$ GainControl | Defined$ Self | ValidTgts$ Opponent | TgtPrompt$ Select target opponent | NewController$ Targeted",
                              f"SVar:{ref}:DB$ GainLife | Defined$ You | LifeAmount$ 2",
                              f"SVar:{ref}:DB$ GainLife | Defined$ You | LifeAmount$ 2 | ConditionPresent$ Planeswalker.Nissa+YouCtrl",
                              f"SVar:{ref}:DB$ GainLife | LifeAmount$ 1 | ConditionPresent$ Mutant.Other+YouCtrl | ConditionCompare$ GE1",
                              f"SVar:{ref}:DB$ GainLife | Defined$ Player.Opponent | LifeAmount$ 1",
                              f"SVar:{ref}:DB$ GainLife | Defined$ You | LifeAmount$ 1",
                              f"SVar:{ref}:DB$ Draw | NumCards$ 1",
                              f"SVar:{ref}:DB$ Draw | Defined$ You | NumCards$ 1",
                              f"SVar:{ref}:DB$ Mill | Defined$ You | NumCards$ 2"):
                    continue
                if effect == f"SVar:{ref}:DB$ PutCounter | Defined$ Self | CounterType$ CHARGE | CounterNum$ 1":
                    continue
                if (effect.startswith(f"SVar:{ref}:DB$ DelayedTrigger | Mode$ Phase | Phase$ End of Turn | ")
                        and "Execute$ DBControl |" in effect):
                    continue
                if effect in (f"SVar:{ref}:DB$ PutCounter | Defined$ Self | CounterType$ {kind} | CounterNum$ 1"
                              for kind in ("PRESSURE", "BRICK")):
                    continue
                if effect.startswith((f"SVar:{ref}:DB$ DelayedTrigger | Mode$ SpellCast | ",
                                      f"SVar:{ref}:DB$ DelayedTrigger | Mode$ SpellAbilityCast | ")):
                    continue
                # Mana production can move counters, exhaust a mine or give
                # life. These effects still resolve in SA, but are not damage.
                if effect.startswith((f"SVar:{ref}:DB$ PutCounter | Defined$ Self | ",
                                      f"SVar:{ref}:DB$ GainLife | Defined$ You | ",
                                      f"SVar:{ref}:DB$ Dig | ",
                                      f"SVar:{ref}:DB$ ChooseColor | ",
                                      f"SVar:{ref}:DB$ Poison | ",
                                      f"SVar:{ref}:DB$ Effect | ",
                                      f"SVar:{ref}:DB$ RollDice | ",
                                      f"SVar:{ref}:DB$ Draft | Spellbook$ ",
                                      f"SVar:{ref}:DB$ Sacrifice | Defined$ Self | ConditionDefined$ Self | ",
                                      f"SVar:{ref}:DB$ Sacrifice | Defined$ Self | ConditionCheckSVar$ ")):
                    continue
                if effect in (f"SVar:{ref}:DB$ SetState | Defined$ Self | Mode$ Transform",
                              f"SVar:{ref}:DB$ RemoveCounter | Defined$ Self | CounterType$ TIME | CounterNum$ 1"):
                    continue
                if (effect == f"SVar:{ref}:DB$ LoseLife | Defined$ You | LifeAmount$ 1 | ConditionCheckSVar$ B | ConditionSVarCompare$ EQ0"
                        and "SVar:B:Count$Blessing.1.0" in lines):
                    risk = f"Some(ManaRisk::LoseUnlessBlessed {{ ability: {index} }})"
                    continue
                if effect == f"SVar:{ref}:DB$ LoseLife | Defined$ Player | LifeAmount$ 1":
                    # Include life lost by the source controller in the AI's lethal-risk estimate.
                    risk = f"Some(ManaRisk::Damage {{ ability: {index}, amount: 1 }})"
                    continue
                amount = int(effect.split("NumDmg$ ", 1)[1].split()[0])
                risk = f"Some(ManaRisk::Damage {{ ability: {index}, amount: {amount} }})"
        if paid:
            if risk != "None":
                raise ValueError("Mixed damage and life-payment modes require separate risk metadata")
            # Keep the existing representation for sources with no free mode.
            risk = ("Some(ManaRisk::PayLife)" if len(paid) == len(mana)
                    else f"Some(ManaRisk::PayLifeModes(&{paid}))")
        for line in lines:
            if line.startswith("A:AB$ Draw ") and " T Sac<1/CARDNAME>" in line:
                # Computed draws must use the engine's choices and count at resolution.
                value = line.split("NumCards$ ")[1].split()[0]
                if value == "X":
                    continue
                amount = int(value)
                cost = lines[-1].split("\\n")[-1].split(", {T}, Sacrifice")[0]
                draw = f'Some(("{cost}", {amount}))'
    return draw, risk


# A token name alone is not an identity (for example, 1/1 and 2/2 Spirits).
# Verify the generator and the referenced definition together, including Oracle.
TOKEN_TYPES = {term["en"]: term["zh"] for filename in ("TokenTypeAliases", "SearchTypeLabels")
               for term in json.loads((ASSETS.parent / "Resources" / (filename + ".json")).read_text(encoding="utf-8-sig"))["entries"]
               if term.get("zh")}
TOKEN_COLORS = {"colorless": (0, "无色"), "white": (1, "白色"), "blue": (2, "蓝色"),
                "black": (4, "黑色"), "red": (8, "红色"), "green": (16, "绿色")}
TOKEN_ABILITIES = {"Flying": "飞行", "Haste": "敏捷", "Vigilance": "警戒", "Trample": "践踏",
                   "Deathtouch": "死触", "Reach": "延势", "Defender": "守军", "Lifelink": "系命",
                   "Prowess": "灵技"}


# Only standalone triggers producing a known, unmodified artifact.
# Bind cost and effect to the token script, not just the English subtype.
ARTIFACT_TOKENS = {
    "Treasure": ("c_a_treasure_sac", "珍宝", "{T}，牺牲此衍生物：加一点任意颜色的法术力。",
                 "Mana | Cost$ T Sac<1/CARDNAME> | Produced$ Any | SpellDescription$ Add one mana of any color.",
                 "{T}, Sacrifice this token: Add one mana of any color."),
    "Food": ("c_a_food_sac", "食品", "{2}，{T}，牺牲此衍生物：你获得3点生命。",
             "GainLife | Cost$ 2 T Sac<1/CARDNAME> | LifeAmount$ 3 | SpellDescription$ You gain 3 life.",
             "{2}, {T}, Sacrifice this token: You gain 3 life."),
    "Clue": ("c_a_clue_draw", "线索", "{2}，牺牲此衍生物：抓一张牌。",
             "Draw | Cost$ 2 Sac<1/CARDNAME> | NumCards$ 1 | SpellDescription$ Draw a card.",
             "{2}, Sacrifice this token: Draw a card."),
}


TOKEN_ENTRY = "ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self"
TOKEN_DEATH = "ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self"
TOKEN_TRIGGERS = {
    TOKEN_ENTRY: "When this creature enters",
    TOKEN_DEATH: "When this creature dies",
    TOKEN_DEATH + " | TriggerZones$ Battlefield": "When this creature dies",
    "ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Land.YouCtrl | TriggerZones$ Battlefield":
        "Landfall — Whenever a land you control enters",
    "SpellCast | ValidCard$ Instant,Sorcery | ValidActivatingPlayer$ You | TriggerZones$ Battlefield":
        "Whenever you cast an instant or sorcery spell",
    "SpellCast | ValidCard$ Card.nonCreature | ValidActivatingPlayer$ You | TriggerZones$ Battlefield":
        "Whenever you cast a noncreature spell",
    "Drawn | ValidCard$ Card.YouOwn | Number$ 2 | TriggerZones$ Battlefield":
        "Whenever you draw your second card each turn",
}


TAP_TOKEN = "Taps | ValidCard$ Card.Self | TriggerZones$ Battlefield"
MAY_TAP_TOKEN = "Taps | ValidCard$ Card.Self | OptionalDecider$ You | TriggerZones$ Battlefield"


def token_trigger(line, source=None):
    """Bind the complete trigger to its own printed timing and script reference."""
    if not line.startswith("T:Mode$ "):
        return
    event, _, rest = line[8:].partition(" | Execute$ ")
    key, _, desc = rest.partition(" | TriggerDescription$ ")
    timing = TOKEN_TRIGGERS.get(event)
    if source and event in {TAP_TOKEN, MAY_TAP_TOKEN}:
        subject = source.split(",")[0] if source == "Emmara, Soul of the Accord" else "this creature"
        timing = f"Whenever {subject} becomes tapped"
        if event == MAY_TAP_TOKEN:
            if not desc.startswith(timing + ", you may create ") or not re.fullmatch(r"\w+", key):
                return
            return key, desc, desc[len(timing + ", you may "):]
    if not timing or not re.fullmatch(r"\w+", key):
        return
    if event == TOKEN_DEATH and desc.startswith("Rat Tail — "):
        timing = "Rat Tail — " + timing
    if desc.startswith(timing + ", "):
        return key, desc, desc[len(timing) + 2:]


def artifact_definition(kind, tokens):
    key, zh, ability, activation, printed = ARTIFACT_TOKENS[kind]
    script = tokens.get(key, "").strip()
    expected = (f"Name:{kind} Token\nManaCost:no cost\nColors:colorless\nTypes:Artifact {kind}\n"
                f"A:AB$ {activation}\nOracle:{printed}")
    if script == expected:
        return key, script, zh, 0, ability


def artifact_token_family(text, tokens):
    lines = text.strip().splitlines()
    if len(lines) < 7 or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1]):
        return
    if not re.fullmatch(r"Types:(?:Artifact )?Creature [A-Za-z -]+", lines[2]) or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
        return
    oracle = lines.pop()
    if lines[-1].startswith("K:TypeCycling:"):
        cycling = re.fullmatch(r"K:TypeCycling:(Forest|Swamp|Basic):(1|2|1 G)", lines.pop())
        if not cycling:
            return
        tag = cycling[1] if cycling[1] != "Basic" else "Basic land"
        noun = tag if tag != "Basic land" else "basic land"
        cost = "".join("{" + c + "}" for c in cycling[2].split())
        suffix = f"\\n{tag}cycling {cost} ({cost}, Discard this card: Search your library for a {noun} card, reveal it, put it into your hand, then shuffle.)"
        if not oracle.endswith(suffix):
            return
        oracle = oracle[:-len(suffix)]
    trigger = token_trigger(lines[-2])
    if (not trigger or not lines[-2].startswith(("T:Mode$ " + TOKEN_ENTRY, "T:Mode$ " + TOKEN_DEATH))
            or any(not kw.startswith("K:") for kw in lines[4:-2])):
        return
    ref, desc, printed_effect = trigger
    for kind, (key, zh, _, _, printed) in ARTIFACT_TOKENS.items():
        definition = artifact_definition(kind, tokens)
        if not definition:
            continue
        for amount in (1, 2):
            if kind == "Clue":
                if amount != 1:
                    continue
                effect, action = "investigate.", "Investigate"
                reminder = "Create a Clue token. It's an artifact"
            else:
                effect = f"create a {kind} token." if amount == 1 else f"create two {kind} tokens."
                action = f"Token | TokenAmount$ {amount} | TokenScript$ {key} | TokenOwner$ You"
                reminder = "It's an artifact" if amount == 1 else "They're artifacts"
            if printed_effect != effect or lines[-1] != f"SVar:{ref}:DB$ {action}":
                continue
            oracle = oracle.removesuffix(f' ({reminder} with "{printed}")')
            if not oracle.endswith(desc):
                return
            prefix = oracle[:-len(desc)]
            if prefix != "Oracle:" and not prefix.endswith("\\n"):
                return
            prefix = prefix.removesuffix("\\n")
            if not prefix.startswith("Oracle:") or not safe_family("\n".join(lines[:-2] + [prefix])):
                return
            rule = "探查。（派出一个线索衍生物。）" if kind == "Clue" else f"派出{amount}个{zh}衍生物。"
            return *definition, rule


def counter_token_family(text, tokens):
    """Counter one spell, then create fixed tokens for a specific controller."""
    lines = text.strip().splitlines()
    if (len(lines) != 6 or lines[2] != "Types:Instant"
            or not re.fullmatch(r"ManaCost:(?:[1-9] )?U(?: U)?", lines[1])):
        return
    action = re.fullmatch(
        r"A:SP\$ Counter \| TargetType\$ Spell \| ValidTgts\$ ([A-Za-z.,]+)"
        r"(?: \| TgtPrompt\$ Select target (.+?) spell)? \| SubAbility\$ (\w+) \| SpellDescription\$ (.+)", lines[3])
    if not action:
        return
    valid, prompt, ref, desc = action.groups()
    target = {
        "Creature": ("creature", "生物"), "Card.Creature": ("creature", "生物"),
        "Creature,Planeswalker": ("creature or planeswalker", "生物或鹏洛客"),
        "Card.nonCreature": ("noncreature", "非生物"),
        "Card.Artifact,Card.Creature,Card.Planeswalker": ("artifact, creature, or planeswalker", "神器、生物或鹏洛客"),
        "Enchantment,Instant,Sorcery": ("enchantment, instant, or sorcery", "结界、瞬间或法术"),
    }.get(valid)
    if not target or prompt not in (None, target[0]):
        return
    prefix = f"Counter target {target[0]} spell. "
    sub = re.fullmatch(r"SVar:(\w+):DB\$ Token \| TokenAmount\$ ([12]) \| TokenScript\$ (\w+)"
                       r" \| TokenOwner\$ (You|TargetedController)", lines[4])
    if not sub or sub[1] != ref or not desc.startswith(prefix):
        return
    amount, key, owner = sub.groups()[1:]
    other = owner == "TargetedController"
    create = desc[len(prefix):]
    if key == ARTIFACT_TOKENS["Treasure"][0]:
        definition = artifact_definition("Treasure", tokens)
        noun, tip = ("a Treasure token.", "It's an artifact") if amount == "1" else (
            "two Treasure tokens.", "They're artifacts")
        reminder = f' ({tip} with "{ARTIFACT_TOKENS["Treasure"][-1]}")'
        base = prefix + ("Its controller creates " if other else "You create ") + noun
        if not definition or desc not in (base, base + reminder) or lines[5] != "Oracle:" + base + reminder:
            return
        rule = f"派出{amount}个珍宝衍生物。"
    else:
        verb = "Its controller creates " if other else "Create "
        if not create.startswith(verb) or lines[5] != "Oracle:" + desc:
            return
        spec = creature_token_definition(tokens, key, amount, False, "Create " + create[len(verb):])
        if not spec:
            return
        *definition, rule = spec
    subject = "其操控者" if other else "你"
    return *definition, f"反击目标{target[1]}咒语。{subject}{rule}"


def token_family(text, tokens):
    lines = text.strip().splitlines()
    paired = False
    if len(lines) < 5 or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1]):
        return
    instant = lines[2] in ("Types:Instant", "Types:Sorcery")
    if instant:
        if len(lines) != 5:
            return
        effect, sep, desc = lines[3].partition(" | SpellDescription$ ")
        if not sep or not effect.startswith("A:SP$ Token | ") or lines[4] != "Oracle:" + desc:
            return
    else:
        if len(lines) < 7 or not re.fullmatch(r"Types:(?:Legendary |Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2]):
            return
        if not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
            return
        trig = token_trigger(lines[-3], lines[0].removeprefix("Name:"))
        if not trig or not trig[2].startswith("create ") or not lines[-2].startswith("SVar:" + trig[0] + ":DB$ Token | "):
            return
        if not lines[-1].endswith(trig[1]):
            return
        # Reuse the same PT / keyword check as ordinary permanents.
        prefix = lines[-1][:-len(trig[1])]
        if (prefix != "Oracle:" and not prefix.endswith("\\n")) or any(not kw.startswith("K:") for kw in lines[4:-3]):
            return
        prefix = prefix.removesuffix("\\n")
        base = lines[:-3] + [prefix]
        # Validate the ordinary body independently. SA still parses the full
        # legendary type line and applies the legend rule.
        base[2] = base[2].replace("Types:Legendary Creature ", "Types:Creature ")
        paired = lines[4:-3] == ["K:Prowess"]
        if paired:
            if not lines[-3].startswith("T:Mode$ " + PROWESS_EVENT + " | ") or prefix not in {
                    "Oracle:" + rule for rule in PROWESS_LINES}:
                return
        elif not prefix.startswith("Oracle:") or not safe_family("\n".join(base)):
            return
        desc = "C" + trig[2][1:]
        effect = lines[-2]
    fields = effect.split(" | ")[1:]
    args = dict(f.partition("$ ")[::2] for f in fields)
    if len(args) != len(fields) or args.keys() - {"TokenAmount", "TokenScript", "TokenOwner", "TokenTapped"}:
        return
    tapped = args.get("TokenTapped")
    if tapped is not None and tapped != "True":
        return
    amount, key = args.get("TokenAmount", "1"), args.get("TokenScript")
    if args.get("TokenOwner") != "You" or amount not in {"1","2","3","4","5","6","7"} or key not in tokens:
        return
    definition = creature_token_definition(tokens, key, amount, tapped, desc, paired)
    if definition and not instant and lines[-3].startswith("T:Mode$ " + MAY_TAP_TOKEN + " | "):
        return *definition[:-1], "你可以" + definition[-1]
    return definition


def creature_token_definition(tokens, key, amount, tapped, desc, paired=False):
    script = tokens.get(key, "").strip()
    parts = script.splitlines()
    if len(parts) < 6 or parts[1] != "ManaCost:no cost" or not parts[2].startswith("Colors:"):
        return
    colors = parts[2][7:].split(",")
    types = re.fullmatch(r"Types:(Artifact |Enchantment )?Creature ([A-Za-z ]+)", parts[3])
    if not types or any(c not in TOKEN_COLORS for c in colors) or not re.fullmatch(r"PT:\d+/\d+", parts[4]):
        return
    noun, sub = types[1] or "", types[2]
    if parts[0] != f"Name:{sub} Token" or any(t not in TOKEN_TYPES for t in sub.split()):
        return
    keys = [s[2:] for s in parts[5:-1] if s.startswith("K:")]
    if paired or "Prowess" in keys:
        if not paired or keys != ["Prowess"] or key != "w_1_1_monk_prowess" or amount != "1" or tapped:
            return
    if len(keys) != len(parts)-6 or any(k not in TOKEN_ABILITIES for k in keys):
        return
    if parts[-1].lower() != "oracle:" + ", ".join(keys).lower():
        return
    pt = parts[4][3:]
    count = ["", "a", "two", "three", "four", "five", "six", "seven"][int(amount)]
    if tapped:
        count += " tapped"
    expected = f"Create {count} {pt} {' and '.join(colors)} {sub} {noun.lower()}creature token"
    if amount != "1":
        expected += "s"
    if keys:
        expected += " with " + " and ".join(keys).lower()
    if desc != expected + ".":
        return
    name = "／".join(TOKEN_TYPES[t] for t in sub.split())
    zh = "和".join(TOKEN_COLORS[c][1] for c in colors)
    ability = "、".join(TOKEN_ABILITIES[k] for k in keys)
    extra = {"Artifact ": "神器", "Enchantment ": "结界", "": ""}[noun]
    rule = f"派出{amount}个{pt}{zh}{name}衍生{extra}生物" + (f"，且具有{ability}" if ability else "") + "。"
    if tapped:
        rule += "这些衍生物横置进战场。" if amount != "1" else "此衍生物横置进战场。"
    return key, script, name, sum(TOKEN_COLORS[c][0] for c in colors), ability, rule


# One temporary modifier, no implicit durations or scripted follow-up choices.
# SA owns payment, layers, targeting, priority and cleanup. The adapter only
# records a checked description, action kind and AI target preference.
PUMP_KW = {
    "First Strike": "先攻", "Double Strike": "连击", "Flying": "飞行", "Reach": "延势",
    "Lifelink": "系命", "Haste": "敏捷", "Vigilance": "警戒", "Trample": "践踏",
    "Deathtouch": "死触", "Hexproof": "辟邪", "Indestructible": "不灭", "Shroud": "帷幕",
}
PUMP_REMINDERS = {
    "Hexproof": "It can't be the target of spells or abilities your opponents control.",
    "Shroud": "It can't be the target of spells or abilities.",
    "Indestructible": """Damage and effects that say "destroy" don't destroy it.""",
    "Trample": "It can deal excess combat damage to the player or planeswalker it's attacking.",
    "Deathtouch": "Any amount of damage it deals to a creature is enough to destroy it.",
    "First Strike": "It deals combat damage before creatures without first strike.",
    "Haste": "It can attack and {T} this turn.",
    "Lifelink": "Damage dealt by the creature also causes its controller to gain that much life.",
    "Reach": "It can block creatures with flying.",
    "Double Strike": "It deals both first-strike and regular combat damage.",
}
PUMP_TARGETS = {
    "Creature": ("target creature", "目标生物"),
    "Creature.YouCtrl": ("target creature you control", "目标由你操控的生物"),
    "Creature.OppCtrl": ("target creature an opponent controls", "目标由对手操控的生物"),
    "Creature.Other": ("another target creature", "另一个目标生物"),
    "Creature.YouCtrl+Other": ("another target creature you control", "另一个目标由你操控的生物"),
    "Creature.Other+YouCtrl": ("another target creature you control", "另一个目标由你操控的生物"),
}


GROUP_SUBJECTS = {
    "Creature.YouCtrl": ("Creatures you control", "由你操控的所有生物"),
    "Creature.OppCtrl": ("Creatures your opponents control", "由对手操控的所有生物"),
    "Creature": ("All creatures", "所有生物"),
}
GROUP_REMINDERS = {
    "Haste": "They can attack and {T} even if they just came under your control.",
    "Reach": "They can block creatures with flying.",
    "Double Strike": "They deal both first-strike and regular combat damage.",
    "Shroud": "They can't be the targets of spells or abilities.",
    "Trample": "Each of those creatures can deal excess combat damage to the player or planeswalker it's attacking.",
    "Indestructible": 'Damage and effects that say "destroy" don\'t destroy them.',
}


def group_pump_family(text):
    lines = text.strip().splitlines()
    if (len(lines) != 5 or not lines[0].startswith("Name:") or
            not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1]) or
            lines[2] not in ("Types:Instant", "Types:Sorcery") or not lines[3].startswith("A:SP$ PumpAll | ")):
        return
    parts = lines[3].split(" | ")[1:]
    props = dict(p.split("$ ", 1) for p in parts if "$ " in p)
    if len(props) != len(parts):
        return
    group = props.pop("ValidCards", "")
    if group not in GROUP_SUBJECTS:
        return
    subject, zh = GROUP_SUBJECTS[group]
    desc = props.pop("SpellDescription", "")
    changes, labels = [], []
    delta = [0, 0]
    if "NumAtt" in props or "NumDef" in props:
        a = props.pop("NumAtt", "+0")
        d = props.pop("NumDef", "-0" if a.startswith("-") else "+0")
        if not all(re.fullmatch(r"[+-](?:[0-9]|10)", s) for s in (a, d)):
            return
        delta = [int(a), int(d)]
        changes.append(f"get {a}/{d}")
        labels.append(f"得{a}/{d}")
    if "IsCurse" in props and (props.pop("IsCurse") != "True" or delta[1] >= 0):
        return
    kw = props.pop("KW", "")
    if kw:
        keys = kw.split(" & ")
        if (group != "Creature.YouCtrl" or len(keys) > 3 or len(set(keys)) != len(keys)
                or set(keys) - (GROUP_REMINDERS.keys() | {"Vigilance", "Lifelink", "First Strike"})):
            return
        names = " and ".join(keys) if len(keys) < 3 else ", ".join(keys[:2]) + ", and " + keys[2]
        changes.append("gain " + names.lower())
        labels.append("获得" + "与".join(PUMP_KW[k] for k in keys) + "异能")
    if props or not changes:
        return
    body = subject + " " + " and ".join(changes)
    if desc not in (body + " until end of turn.", "Until end of turn, " + body.lower() + "."):
        return
    rule = "Oracle:" + desc
    if lines[4] != rule and (kw not in GROUP_REMINDERS or lines[4] != rule + " (" + GROUP_REMINDERS[kw] + ")"):
        return
    return "直到回合结束，" + zh + "且".join(labels) + "。", False, delta, "", False


def counter_rule(valid, fields, *, entry=False, self_creature=False):
    if valid in ("Creature", "Creature.YouCtrl"):
        target, zh = TARGETS[valid]
    elif entry and valid in ("Creature.YouCtrl+Other", "Creature.Other+YouCtrl"):
        target, zh = "another target creature you control", "另一个由你操控的目标生物"
    elif self_creature and not valid and fields.get("Defined") == "Self":
        fields.pop("Defined")
        target, zh = "this creature", "此生物"
    else:
        return
    if valid:
        fields.pop("TgtPrompt", None)
    kind = fields.pop("CounterType", "")
    n = fields.pop("CounterNum", "")
    if fields or kind not in ("P1P1", "M1M1") or not re.fullmatch("[1-4]", n):
        return
    word = ("a", "two", "three", "four")[int(n) - 1]
    symbol = "+1/+1" if kind == "P1P1" else "-1/-1"
    rule = f"Put {word} {symbol} counter{'s' if n != '1' else ''} on {target}."
    return rule, f"在{zh}上放置{n}个{symbol}指示物。", int(n) * (1 if kind == "P1P1" else -1)


def put_counter_family(text):
    """Reuse the target menu and AI stat estimate. SA places the actual counters."""
    lines = text.strip().splitlines()
    if (len(lines) < 5 or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])):
        return
    oracle = lines.pop()[7:].split("\\n")
    rule = oracle.pop()
    action, *parts = lines.pop().split(" | ")
    spell = lines[2] in ("Types:Instant", "Types:Sorcery")
    creature = re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2])
    if action != ("A:SP$ PutCounter" if spell else "A:AB$ PutCounter"):
        return
    if creature:
        if (len(lines) < 4 or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])
                or not all(l.startswith("K:") for l in lines[4:])
                or not safe_family("\n".join(lines + ["Oracle:" + "\\n".join(oracle)]))):
            return
    elif len(lines) != 3 or oracle or not (spell or lines[2] in ("Types:Artifact", "Types:Enchantment")):
        return
    fields = dict(p.split("$ ", 1) for p in parts if "$ " in p)
    if len(fields) != len(parts) or not all(fields.values()):
        return
    cost = ""
    if not spell:
        payment = fields.pop("Cost", "")
        if not re.fullmatch(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*(?: T)?|T", payment):
            return
        cost = "".join("{" + sym + "}" for sym in payment.split())
    desc = fields.pop("SpellDescription", "")
    valid = fields.pop("ValidTgts", "")
    spec = counter_rule(valid, fields, self_creature=bool(creature))
    if not spec or desc != spec[0] or rule != (cost.replace("}{T}", "}, {T}") + ": " if cost else "") + desc:
        return
    return spec[1], bool(valid), [spec[2]] * 2, cost, False


def pump_family(text):
    lines = text.strip().splitlines()
    if len(lines) < 5 or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1]):
        return
    if not lines[-1].startswith("Oracle:"):
        return
    oracle = lines.pop()[7:].split("\\n")
    spell = lines[2] in ("Types:Instant", "Types:Sorcery")
    if not spell and not re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2]):
        return
    if not spell and lines[-1] == "K:TypeCycling:Mountain:1":
        if oracle.pop() != "Mountaincycling {1} ({1}, Discard this card: Search your library for a Mountain card, reveal it, put it into your hand, then shuffle.)":
            return
        lines.pop()
    if not oracle or len(lines) < 4:
        return
    rule = oracle.pop()
    trigger = lines[-1].startswith("SVar:")
    if trigger:
        if spell:
            return
        effect = lines.pop()
        t = re.fullmatch(r"T:Mode\$ Attacks \| ValidCard\$ Card\.Self \| Execute\$ (\w+) \| TriggerDescription\$ (Whenever this creature attacks, .+)", lines.pop())
        if not t or t[2] != rule or not effect.startswith(f"SVar:{t[1]}:DB$ Pump | "):
            return
        desc = t[2].removeprefix("Whenever this creature attacks, ")
    else:
        effect = lines.pop()
        if not effect.startswith("A:SP$ Pump | " if spell else "A:AB$ Pump | "):
            return
    if spell:
        if len(lines) != 3 or oracle:
            return
    else:
        if (len(lines) < 4 or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])
                or not all(l.startswith("K:") for l in lines[4:])
                or not safe_family("\n".join(lines + ["Oracle:" + "\\n".join(oracle)]))):
            return
    parts = effect.split(" | ")[1:]
    props = dict(p.split("$ ", 1) for p in parts if "$ " in p)
    if len(props) != len(parts):
        return
    cost = ""
    if not trigger:
        desc = props.pop("SpellDescription", "")
        if not spell:
            payment = props.pop("Cost", "")
            if not re.fullmatch(r"(?:[1-9]|[WUBRG]|T)(?: [WUBRG])*(?: T)?", payment) or payment.startswith("T "):
                return
            cost = "".join("{" + sym + "}" for sym in payment.split())
        reminder = PUMP_REMINDERS.get(props.get("KW"))
        if reminder:
            rule = rule.removesuffix(" (" + reminder + ")")
        printed_cost = cost.replace("}{T}", "}, {T}")
        if rule not in [(c + ": " if c else "") + desc for c in (cost, printed_cost)]:
            return
        cost = printed_cost
    valid = props.pop("ValidTgts", "")
    if valid in PUMP_TARGETS:
        subject, zh = PUMP_TARGETS[valid]
        props.pop("TgtPrompt", None)
    elif not spell and not valid and props.pop("Defined", "") == "Self":
        subject, zh = ("it" if trigger else "this creature"), "此生物"
    else:
        return
    if not trigger:
        subject = subject.capitalize()
    limit = props.pop("ActivationLimit", None)
    if limit is not None and (not cost or limit != "1"):
        return
    stats = ""
    if "NumAtt" in props or "NumDef" in props:
        power = props.pop("NumAtt", "+0")
        tough = props.pop("NumDef", "+0")
        # Some scripts omit the positive sign. Still require the signed
        # modifier in both the printed rule and the ability description.
        if re.fullmatch(r"[0-9]", power):
            power = "+" + power
        if re.fullmatch(r"[0-9]", tough):
            tough = "+" + tough
        stats = f"{power}/{tough}"
        if not re.fullmatch(r"[+-]\d/[+-]\d", stats):
            return
        if "-0/" in desc and power == "+0":
            stats = "-0/" + tough
        if "/-0" in desc and tough == "+0":
            stats = power + "/-0"
    keywords = props.pop("KW", "").split(" & ") if "KW" in props else []
    if props or (not stats and not keywords) or len(keywords) > 2 or set(keywords) - PUMP_KW.keys():
        return
    changes, labels = [], []
    if stats:
        changes.append("gets " + stats)
        labels.append("得" + stats)
    if keywords:
        changes.append("gains " + " and ".join(keywords).lower())
        labels.append("获得" + "与".join(PUMP_KW[k] for k in keywords) + "异能")
    expected = subject + " " + " and ".join(changes) + " until end of turn."
    if limit:
        expected += " Activate only once each turn."
    if desc != expected:
        return
    label = "直到回合结束，" + zh + "且".join(labels) + "。"
    delta = [int(value) for value in stats.split("/")] if stats else [0, 0]
    return label, bool(valid), delta, cost, trigger


# A single permanent from the battlefield. Check the script, oracle and the
# Chinese request together. SA re-evaluates eligibility at resolution.
REMOVAL_TARGETS = {
    "Creature,Enchantment": ("creature or enchantment", "生物或结界"),
    "Creature,Planeswalker": ("creature or planeswalker", "生物或鹏洛客"),
    "Creature,Land": ("creature or land", "生物或地"),
    "Creature,Vehicle": ("creature or Vehicle", "生物或载具"),
    "Creature.OppCtrl,Enchantment.OppCtrl": ("creature or enchantment an opponent controls", "由对手操控的生物或结界"),
    "Artifact,Land": ("artifact or land", "神器或地"),
    "Enchantment,Land": ("enchantment or land", "结界或地"),
    "Artifact,Creature,Planeswalker": ("artifact, creature, or planeswalker", "神器、生物或鹏洛客"),
    "Artifact,Enchantment,Planeswalker": ("artifact, enchantment, or planeswalker", "神器、结界或鹏洛客"),
    "Artifact,Enchantment,Land": ("artifact, enchantment, or land", "神器、结界或地"),
    "Artifact,Enchantment,Creature.withFlying": ("artifact, enchantment, or creature with flying", "神器、结界或具飞行异能的生物"),
    "Artifact,Enchantment,Creature.powerGE4": ("artifact, enchantment, or creature with power 4 or greater", "神器、结界或力量等于或大于4的生物"),
    "Creature.nonArtifact": ("nonartifact creature", "非神器生物"),
    "Creature.untapped": ("untapped creature", "未横置的生物"),
    "Creature.withoutFlying": ("creature without flying", "不具飞行异能的生物"),
    "Creature.withDefender": ("creature with defender", "具守军异能的生物"),
    "Creature.nonLegendary": ("nonlegendary creature", "非传奇生物"),
    "Creature.Legendary": ("legendary creature", "传奇生物"),
    "Creature.Black": ("black creature", "黑色生物"),
    "Creature.nonBlack": ("nonblack creature", "非黑色生物"),
    "Creature.nonWhite": ("nonwhite creature", "非白色生物"),
    "Creature.nonRed": ("nonred creature", "非红色生物"),
    "Creature.Human": ("Human creature", "人类生物"),
    "Creature.nonMerfolk": ("non-Merfolk creature", "非人鱼生物"),
    "Creature.MonoColor": ("monocolored creature", "单色生物"),
    "Creature.Green,Creature.White": ("green or white creature", "绿色或白色生物"),
    "Permanent.nonLand": ("nonland permanent", "非地永久物"),
    "Permanent.nonCreature": ("noncreature permanent", "非生物永久物"),
    "Permanent.White": ("white permanent", "白色永久物"),
    "Permanent.nonWhite": ("nonwhite permanent", "非白色永久物"),
    "Permanent.Black,Permanent.Red": ("black or red permanent", "黑色或红色永久物"),
    "Permanent.MonoColor": ("monocolored permanent", "单色永久物"),
    "Artifact.nonCreature": ("noncreature artifact", "非生物神器"),
    "Creature.attacking,Creature.blocking": ("attacking or blocking creature", "进行攻击或阻挡的生物"),
    "Creature.attacking": ("attacking creature", "进行攻击的生物"),
    "Creature.blocking": ("blocking creature", "进行阻挡的生物"),
}


def removal_target(valid):
    if valid in REMOVAL_TARGETS:
        return REMOVAL_TARGETS[valid]
    m = re.fullmatch(r"(Creature|Permanent)\.(power|toughness|cmc)(LE|GE|EQ)([1-9])", valid)
    if not m:
        return
    kind, metric, relation, value = m.groups()
    if kind == "Permanent" and metric != "cmc":
        return
    noun = {"Creature": "生物", "Permanent": "永久物"}[kind]
    attr, zh = {"power": ("power", "力量"), "toughness": ("toughness", "防御力"),
                "cmc": ("mana value", "法术力值")}[metric]
    bound, cmp = {"LE": (" or less", "等于或小于"), "GE": (" or greater", "等于或大于"),
                  "EQ": ("", "等于")}[relation]
    return f"{kind.lower()} with {attr} {value}{bound}", f"{zh}{cmp}{value}的{noun}"


def removal_with_life(text):
    """Keep the beneficiary and amount tied to the complete removal spell."""
    lines = text.strip().splitlines()
    if (len(lines) not in (6, 7) or not lines[0].startswith("Name:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or lines[2] not in ("Types:Instant", "Types:Sorcery")
            or not lines[3].startswith("A:SP$ ") or not lines[-1].startswith("Oracle:")):
        return
    parts = lines[3].split(" | ")
    fields = dict(x.split("$ ", 1) for x in parts if "$ " in x)
    if len(fields) != len(parts) or fields.pop("SubAbility", "") != "DBGain":
        return
    op = fields.pop("A:SP")
    valid = fields.pop("ValidTgts", "")
    if valid not in {"Creature", "Creature.withFlying", "Creature.nonBlack", "Creature.tapped",
                     "Creature.powerGE4", "Creature,Planeswalker", "Artifact,Creature", "Artifact,Enchantment",
                     "Land", "Enchantment", "Any", "Player,Planeswalker", "Opponent,Planeswalker"}:
        return
    if valid in TARGETS:
        noun, zh = TARGETS[valid]
    elif valid == "Creature.tapped":
        noun, zh = "target tapped creature", "目标已横置的生物"
    elif valid == "Artifact,Creature":
        noun, zh = "target artifact or creature", "目标神器或生物"
    else:
        en, cn = removal_target(valid)
        noun, zh = "target " + en, "目标" + cn
    if fields.pop("TgtPrompt", "Select " + noun) != "Select " + noun:
        return
    name = lines[0][5:]
    rule = fields.pop("SpellDescription", "").replace("CARDNAME", name)
    if rule != lines[-1][7:].replace("CARDNAME", name):
        return
    if op == "DealDamage" and set(fields) == {"NumDmg"} and re.fullmatch(r"[1-9]|10", fields["NumDmg"]):
        n = fields["NumDmg"]
        primary, label = f"{name} deals {n} damage to {noun}", f"对{zh}造成{n}点伤害"
    elif valid in ("Any", "Player,Planeswalker", "Opponent,Planeswalker"):
        return
    elif op == "Destroy" and not fields:
        primary, label = f"Destroy {noun}", f"消灭{zh}"
    elif op == "ChangeZone" and fields == {"Origin": "Battlefield", "Destination": "Exile"}:
        primary, label = f"Exile {noun}", f"放逐{zh}"
    elif op == "ChangeZone" and fields == {"Origin": "Battlefield", "Destination": "Hand"}:
        primary, label = f"Return {noun} to its owner's hand", f"将{zh}移回其拥有者手上"
    else:
        return
    if len(lines) == 7:
        if (primary == "Exile target creature" and lines[4:6] == [
                "SVar:DBGain:DB$ GainLife | Defined$ TargetedController | LifeAmount$ X",
                "SVar:X:TargetedLKICopy$CardPower"]
                and rule == primary + ". Its controller gains life equal to its power."):
            return label + "。其操控者获得等同于该生物力量的生命。"
        return
    gain = re.fullmatch(r"SVar:DBGain:DB\$ GainLife \| (?:Defined\$ You \| )?LifeAmount\$ ([1-9]|10)", lines[4])
    if gain and rule in (f"{primary}. You gain {gain[1]} life.", f"{primary} and you gain {gain[1]} life."):
        return label + f"。你获得{gain[1]}点生命。"


def removal_family(text):
    if "DB$ GainLife " in text:
        return removal_with_life(text)
    lines = text.strip().splitlines()
    if (len(lines) != 5 or not lines[0].startswith("Name:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or lines[2] not in ("Types:Instant", "Types:Sorcery")
            or not lines[3].startswith("A:SP$ ") or not lines[4].startswith("Oracle:")):
        return
    parts = lines[3].split(" | ")
    fields = dict(x.split("$ ", 1) for x in parts if "$ " in x)
    if len(fields) != len(parts):
        return
    verb = fields.pop("A:SP")
    target = removal_target(fields.pop("ValidTgts", ""))
    if not target:
        return
    noun, zh = target
    fields.pop("TgtPrompt", None)
    name = lines[0][5:]
    desc = fields.pop("SpellDescription", "").replace("CARDNAME", name)
    if desc != lines[4][7:].replace("CARDNAME", name):
        return
    if verb == "Destroy" and not fields and desc == f"Destroy target {noun}.":
        return f"消灭目标{zh}。"
    if verb == "ChangeZone" and fields.pop("Origin", "") == "Battlefield":
        if fields == {"Destination": "Exile"} and desc == f"Exile target {noun}.":
            return f"放逐目标{zh}。"
        if fields == {"Destination": "Hand"} and desc == f"Return target {noun} to its owner's hand.":
            return f"将目标{zh}移回其拥有者手上。"
    if verb == "DealDamage" and set(fields) == {"NumDmg"}:
        amount = fields["NumDmg"]
        if re.fullmatch("[1-9]", amount) and desc == f"{name} deals {amount} damage to target {noun}.":
            return f"对目标{zh}造成{amount}点伤害。"


def modal_land(text, *, reviewed_front=False):
    """One modal front and one land with a verified mana ability. Reject other back-face actions."""
    front, sep, back = text.strip().partition("\nALTERNATE\n")
    if not sep or front.count("AlternateMode:Modal\n") != 1:
        return
    front = front.replace("AlternateMode:Modal\n", "")
    lines = back.splitlines()
    if (len(lines) not in (5, 7) or not lines[0].startswith("Name:") or not lines[0][5:].strip()
            or lines[0] == front.partition("\n")[0]
            or lines[1:3] != ["ManaCost:no cost", "Types:Land"]):
        return
    mana = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ ([WUBRG]) \| SpellDescription\$ (?:\{T\}: )?Add \{\1\}\.", lines[-2])
    if mana:
        oracle = "{T}: Add {" + mana[1] + "}."
    elif reviewed_front and len(lines) == 7:
        pair = re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ Combo ([WUBRG]) ([WUBRG]) \| SpellDescription\$ Add \{\1\} or \{\2\}\.", lines[-2])
        if not pair or pair[1] == pair[2]:
            return
        oracle = "{T}: Add {" + pair[1] + "} or {" + pair[2] + "}."
    else:
        return
    life = 0
    if len(lines) == 7:
        desc = "This land enters tapped."
        suffix = ""
        if "PayLife<3>" in lines[4]:
            life = 3
            desc = "As this land enters, you may pay 3 life. If you don't, it enters tapped."
            suffix = " | UnlessCost$ PayLife<3> | UnlessPayer$ You"
        parts = lines[3].split(" | ")
        fields = dict(x.split("$ ", 1) for x in parts if "$ " in x)
        ref = fields.pop("ReplaceWith", "")
        if (len(parts) != 6 or not ref.isidentifier()
                or fields != {"R:Event": "Moved", "ValidCard": "Card.Self", "Destination": "Battlefield",
                              "ReplacementResult": "Updated", "Description": desc}
                or lines[4] != f"SVar:{ref}:DB$ Tap | Defined$ Self | ETB$ True" + suffix):
            return
        oracle = desc + "\\n" + oracle
    if lines[-1] != "Oracle:" + oracle:
        return
    front_land = "\nTypes:Land\n" in front
    if front_land:
        if (len(lines) != 5 or len(front.splitlines()) != 5 or not safe_family(front)
                or not re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ [WUBRG] \| SpellDescription\$ Add \{[WUBRG]\}\.", front.splitlines()[3])):
            return
    elif len(lines) != 7:
        return
    elif front.startswith("Name:Sink into Stupor\n"):
        rule = "Return target spell or nonland permanent an opponent controls to its owner's hand."
        if front.splitlines()[1:] != [
                "ManaCost:1 U U", "Types:Instant",
                "A:SP$ ChangeZone | ValidTgts$ Spell.OppCtrl,Permanent.nonLand+OppCtrl | TgtZone$ Stack,Battlefield | "
                "TgtPrompt$ Select target spell or nonland permanent an opponent controls | Origin$ Stack,Battlefield | "
                "Destination$ Hand | SpellDescription$ " + rule, "Oracle:" + rule]:
            return
    elif not (reviewed_front or safe_family(front) or removal_family(front)):
        return
    return front, lines[0][5:], front_land, life


def sacrifice_ability(text):
    """Validate the complete effect and the source's cost before exposing a target menu."""
    lines = text.splitlines()
    if not lines:
        return
    crypt = lines[0] == "Name:Tormod's Crypt"
    if crypt or lines[0] == "Name:Tormod's Cryptkeeper":
        header = (["ManaCost:0", "Types:Artifact"] if crypt else
                  ["ManaCost:3", "Types:Artifact Creature Golem", "PT:3/2", "K:Vigilance"])
        oracle = ("Oracle:{T}, Sacrifice this artifact" if crypt else
                  r"Oracle:Vigilance\n{T}, Sacrifice this creature")
        if lines[1:] == header + [
            "A:AB$ ChangeZoneAll | Cost$ T Sac<1/CARDNAME> | ValidTgts$ Player | ChangeType$ Card | "
            "Origin$ Graveyard | Destination$ Exile | SpellDescription$ Exile target player's graveyard.",
            oracle + ": Exile target player's graveyard.",
        ]:
            return "ExileGraveyard", "T Sac<1/CARDNAME>", 0, "Player"
    if lines == [
        "Name:Welding Jar", "ManaCost:0", "Types:Artifact",
        "A:AB$ Regenerate | Cost$ Sac<1/CARDNAME> | ValidTgts$ Artifact | "
        "TgtPrompt$ Select target artifact | SpellDescription$ Regenerate target artifact.",
        "Oracle:Sacrifice this artifact: Regenerate target artifact.",
    ]:
        return "Regenerate", "Sac<1/CARDNAME>", 0, "Artifact"


def self_regeneration(script):
    lines = script.strip().splitlines()
    if (len(lines) < 6 or not re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])
            or any(not line.startswith("K:") or line[2:] not in COMBAT_KEYWORDS for line in lines[4:-2])
            or not lines[-1].startswith("Oracle:")):
        return
    ability = re.fullmatch(
        r"A:AB\$ Regenerate \| Cost\$ ((?:[1-9]|[WUBRG])(?: [WUBRG])*) \| "
        r"(?:Defined\$ Self \| )?SpellDescription\$ Regenerate this creature\.", lines[-2])
    if not ability:
        return
    rules = lines[-1][7:].split("\\n")
    cost = "".join("{" + sym + "}" for sym in ability[1].split())
    reminder = (" (The next time this creature would be destroyed this turn, instead tap it, "
                "remove it from combat, and heal all damage on it.)")
    if rules.pop().removesuffix(reminder) != cost + ": Regenerate this creature.":
        return
    if safe_family("\n".join(lines[:-2] + ["Oracle:" + "\\n".join(rules)])):
        return "Regenerate", ability[1], 0, "Self"


def equipment_family(script):
    """One equip cost, one continuous modifier, no secondary abilities."""
    lines = script.strip().splitlines()
    if (len(lines) != 6 or not lines[0].startswith("Name:") or lines[2] != "Types:Artifact Equipment"
            or not re.fullmatch(r"ManaCost:(?:[0-9]|[WUBRG])(?: [WUBRG])*", lines[1])):
        return
    equip, static = sorted(lines[3:5])
    if not re.fullmatch(r"K:Equip:[0-9]", equip):
        return
    cost = equip[8:]
    symbol = "{" + cost + "}"
    rule, _, equip_text = lines[5].partition("\\n")
    reminder = f"{symbol}: Attach to target creature you control. Equip only as a sorcery."
    extra = " This card enters unattached and stays on the battlefield if the creature leaves."
    if equip_text not in (f"Equip {symbol}", f"Equip {symbol} ({reminder})", f"Equip {symbol} ({reminder}{extra})"):
        return
    if rule.startswith("Oracle:") and attachment_modifier(static, rule[7:], "Equipped"):
        return "Equip", cost, 0, "Creature.YouCtrl"


AURA_KW = {**PUMP_KW, "Menace": "威慑", "Intimidate": "威吓", "Fear": "恐惧", "Defender": "守军"}


def aura_family(script):
    """Only creature Auras with an unconditional modifier in one direction."""
    lines = script.strip().splitlines()
    if (len(lines) not in (6, 7) or not lines[0].startswith("Name:") or lines[2] != "Types:Enchantment Aura"
            or not re.fullmatch(r"ManaCost:(?:[0-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or lines[-3] not in ("K:Enchant:Creature", "K:Enchant:Creature:creature")
            or not lines[-1].startswith("Oracle:")):
        return
    rules = lines[-1][7:].split(r"\n")
    if len(lines) == 7:
        if lines[3] != "K:Flash" or rules.pop(0) not in (
                "Flash", "Flash (You may cast this spell any time you could cast an instant.)"):
            return
    if len(rules) != 2 or rules[0] not in (
            "Enchant creature",
            "Enchant creature (Target a creature as you cast this. This card enters attached to that creature.)"):
        return
    modifier = attachment_modifier(lines[-2], rules[1], "Enchanted")
    if not modifier:
        return
    power, tough, keys, loses_flying = modifier
    good = power >= 0 and tough >= 0 and not loses_flying and "Defender" not in keys
    if not good and (power > 0 or tough > 0 or set(keys) - {"Defender"}):
        return
    phrases = []
    if power or tough:
        phrases.append(f"得{power:+d}/-0" if power < 0 and not tough else f"得{power:+d}/{tough:+d}")
    if keys:
        phrases.append("具有" + "与".join(AURA_KW[k] for k in keys) + "异能")
    if loses_flying:
        phrases.append("失去飞行异能")
    if phrases:
        return "结附于生物。所结附的生物" + "且".join(phrases) + "。", good


def attachment_modifier(static, rule, subject):
    parts = static.split(" | ")
    if parts[0] != "S:Mode$ Continuous":
        return
    props = dict(p.split("$ ", 1) for p in parts[1:] if "$ " in p)
    if len(props) != len(parts) - 1:
        return
    if (props.pop("AffectedDefined", ""), props.pop("Affected", "")) not in (
            ("", f"Creature.{subject}By"), (subject, "Creature")):
        return
    changes = []
    power = tough = "0"
    keys = []
    if "AddPower" in props or "AddToughness" in props:
        power, tough = props.pop("AddPower", "0"), props.pop("AddToughness", "0")
        if not all(re.fullmatch(r"-?(?:[0-9]|10)", s) or subject == "Enchanted" and s == "-13"
                   for s in (power, tough)):
            return
        stats = f"{int(power):+d}/{int(tough):+d}"
        if subject == "Enchanted" and int(power) < 0 and not int(tough) and "/-0" in rule:
            stats = f"{power}/-0"
        changes.append(f"gets {stats}")
    if "AddKeyword" in props:
        keys = props.pop("AddKeyword").split(" & ")
        allowed = AURA_KW.keys() if subject == "Enchanted" else AURA_KW.keys() - {"Fear"}
        if len(set(keys)) != len(keys) or set(keys) - allowed:
            return
        words = " and ".join(keys) if len(keys) < 3 else ", ".join(keys[:-1]) + ", and " + keys[-1]
        changes.append("has " + words.lower())
    loses_flying = props.get("RemoveKeyword") == "Flying"
    if loses_flying:
        props.pop("RemoveKeyword")
        changes.append("loses flying")
    desc = props.pop("Description", "")
    expected = subject + " creature " + " and ".join(changes) + "."
    # Some printings include keyword reminders in either or both text fields.
    if props or not changes or any(re.sub(r" \([^()]+\)$", "", s) != expected
                                   for s in (desc, rule)):
        return
    return int(power), int(tough), keys, loses_flying


def activation_metadata(spec, lines):
    kind, cost, amount, target = spec
    if kind == "Equip":
        return kind, "佩带{" + cost + "}", "将此武具附着于目标由你操控的生物。"
    types = next(line for line in lines if line.startswith("Types:")).split(":", 1)[1].split()
    subject = next(zh for en, zh in (("Creature", "生物"), ("Artifact", "神器"), ("Enchantment", "结界"))
                   if en in types)
    fixed, pick = split_sacrifice(cost)
    symbols = fixed.split()
    payment = "".join("{" + s + "}" for s in symbols if s not in ("T", "Sac<1/CARDNAME>"))
    costs = [payment, "{T}" if "T" in symbols else "",
             "牺牲此" + subject if "Sac<1/CARDNAME>" in symbols else ""]
    if pick:
        costs.append("牺牲" + SAC_CHOICES[pick][1])
    if kind == "Peek":
        text = "检视目标牌手的牌库顶牌。" if amount == 1 else "检视目标牌手牌库顶的三张牌。"
        if "Sac<1/CARDNAME>" in symbols:
            text += "在下回合的维持开始时，抓一张牌。"
    elif kind == "Regenerate" and target == "Self":
        text = "重生此生物。"
    elif kind == "DealDamage":
        obj = {"Any": "任意一个目标", "Creature": "目标生物", "Player": "目标牌手"}[target]
        text = f"对{obj}造成{amount}点伤害。"
    else:
        text = {"ExileGraveyard": "放逐目标牌手的坟墓场。", "Regenerate": "重生目标神器。",
                "Mill": f"目标牌手磨{amount}张牌。", "GainLife": f"你获得{amount}点生命。",
                "Draw": "抓一张牌。" if amount == 1 else f"抓{amount}张牌。"}[kind]
    effect = kind if not amount else f"{kind}({amount})"
    return effect, "，".join(part for part in costs if part), text


def load_sources(root):
    lock = (HERE / "Cargo.lock").read_text(encoding="utf-8")
    rev = re.search(r'SA-engine\?rev=([0-9a-f]{40})#\1"', lock).group(1)
    git = ["git", "-C", root]
    if subprocess.check_output(git + ["rev-parse", "HEAD"], text=True).strip() != rev:
        raise ValueError("SA checkout does not match Cargo.lock")
    # Read the pinned tree directly. No external card folder at runtime.
    raw = subprocess.check_output(git + ["archive", "--format=tar", rev, "cards/cardsfolder", "cards/tokenscripts"])
    scripts = defaultdict(list)
    tokens = {}
    headers = []
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as archive:
        for member in archive:
            if not member.isfile() or not member.name.endswith(".txt"):
                continue
            text = archive.extractfile(member).read().decode("utf-8-sig").replace("\r\n", "\n")
            if member.name.startswith("cards/tokenscripts/"):
                key = Path(member.name).stem
                if key in tokens:
                    raise ValueError(f"Duplicate token script {key}")
                tokens[key] = text
                continue
            fields = [x for x in text.splitlines() if x.startswith(("Name:", "Types:", "Colors:", "ManaCost:"))]
            headers.extend(fields)
            names = [line[5:] for line in fields if line.startswith("Name:")]
            if names:
                scripts[names[0]].append(static_script(text))
    if len(scripts) < 30000:
        raise ValueError("Incomplete SA checkout")
    local = {}
    for p in sorted((HERE / "cards").glob("*.txt")):
        text = p.read_text(encoding="utf-8").strip()
        name = text.splitlines()[0].removeprefix("Name:")
        if name not in ORIGINAL.values() or name in local:
            raise ValueError(f"Unexpected local script {name}")
        if name in scripts and [x.strip() for x in scripts[name]] != [text]:
            raise ValueError(f"Review changed SA script: {name}")
        local[name] = text
    zh = {"Treetop Recluse": "树顶遁蛛"}
    for filename in ("zh-CN.txt", "zh-CN.supplement.txt"):
        for line in (ASSETS / "CardTranslations" / filename).read_text(encoding="utf-8-sig").splitlines():
            fields = line.split("|")
            if len(fields) >= 2 and fields[1]:
                zh.setdefault(fields[0], fields[1])
    for line in (ASSETS / "CardTranslations/zh-CN.notes.txt").read_text(encoding="utf-8-sig").splitlines():
        if line.startswith("Yargle, Goliath of Otaria|欧塔利亚巨兽雅骨尔|"):
            name, label, *_ = line.split("|")
            zh.setdefault(name, label)
            break
    # Use the client-reviewed name when the base dictionary only repeats English.
    for line in (ASSETS / "CardTranslations/zh-CN.review.txt").read_text(encoding="utf-8-sig").splitlines():
        fields = line.split("|")
        if len(fields) >= 2 and fields[1] and zh.get(fields[0]) == fields[0]:
            zh[fields[0]] = fields[1]
    import review165
    for name,(label,_) in review165.translations().items():
        if len(scripts.get(name,[]))==1 and review165.sha(scripts[name][0])==review165.REVIEW[name][1]:
            zh.setdefault(name,label)
    import mosaic_profiles
    mosaic_profiles.register(scripts, zh)
    import eclipse_profiles
    eclipse_profiles.register(scripts, zh)
    import alchemy_profiles
    alchemy_profiles.register(scripts, zh)
    import merge_profiles
    merge_profiles.register(scripts, zh)
    import aligned_profiles, table_profiles
    aligned_profiles.register(scripts, zh)
    table_profiles.register(scripts, zh)
    return rev, scripts, tokens, headers, local, zh


def sticker_catalog(scripts, zh, literal):
    # SUNF sheets are setup material. Never register them as playable printings.
    sheets = {name: group[0] for name, group in scripts.items()
              if any("K:StickerSheet:" in body for body in group)}
    checksum = hashlib.sha256("".join(sheets[k] for k in sorted(sheets)).encode()).hexdigest()
    if len(sheets) != 48 or checksum != "3f57160e0cfd6be9598288c4d53b64cb0d3dbee32bf5083fb96091106906041e":
        raise ValueError("Review the SUNF sticker definitions before updating the catalog")
    labels = {}
    for row in (ASSETS / "CardTranslations/zh-CN.txt").read_text(encoding="utf-8-sig").splitlines():
        fields = row.split("|")
        if fields[0] in sheets:
            labels[fields[0]] = fields[3].split("\\n")
    words = {}
    entries = []
    for name, script in sorted(sheets.items()):
        lines = script.splitlines()
        names = [s.split("Word$ ")[1] for s in lines if "Kind$ Name" in s]
        for word, chinese in zip(names, zh[name].split("／"), strict=True):
            if not chinese or words.setdefault(word, chinese) != chinese:
                raise ValueError(f"Inconsistent name sticker: {word}")
        paid = [i for i, line in enumerate(lines) if line.startswith("SVar:STK") and "Tickets$ " in line]
        for i, label in zip(paid, labels[name], strict=True):
            price, text = label.split("～", 1)
            price_sa = int(lines[i].split("Tickets$ ")[1].split()[0])
            if price != "{TK}" * price_sa:
                raise ValueError(f"Recheck sticker ticket cost: {name}")
            if "Kind$ Ability" in lines[i]:
                if not any("\u4e00" <= c <= "\u9fff" for c in text):
                    raise ValueError(f"Missing Chinese sticker text: {name}")
                # Only the display label changes; the rules and word spelling
                # (used for length and vowel counts) remain engine-native.
                lines[i] = lines[i].split(" | Text$ ")[0] + " | Text$ " + text.replace("{TK}", "门票")
        entries.append((name, "\n".join(lines) + "\n"))
    def pairs(items):
        return "&[\n" + "".join(f"({literal(a)},{literal(b)}),\n" for a,b in items) + "]"
    return "(" + pairs(entries) + ",\n" + pairs(sorted(words.items())) + ")"


def build(root, destination):
    rev, scripts, tokens, headers, local, zh = load_sources(root)
    destination.parent.mkdir(parents=True, exist_ok=True)
    write(destination, "\n".join(headers) + "\n")
    accepted = {name: land_entry_script(texts[0]) for name, texts in scripts.items()
                if len(texts) == 1 and name in zh and (safe_family(texts[0]) or
                    "S:Mode$ Continuous | Affected$ Card.Self" in texts[0]
                    and conditional_boost(texts[0].strip().splitlines()))}
    import auto_family
    import entry_profiles
    import batch78
    import atlas_profiles, terra_profiles, mosaic_profiles, eclipse_profiles, alchemy_profiles, merge_profiles, aligned_profiles, table_profiles
    self_triggers = {}
    modules = {}
    reviewed_auras = {}
    for name, (script, check) in auto_family.approved(rev, scripts, zh).items():
        accepted[name] = script
        if check["kind"] == "CreatureAura":
            reviewed_auras[name] = (check["trigger"], check["good"])
            if check.get("entry"):
                self_triggers[name] = check["entry"]
            continue
        self_triggers[name] = check["trigger"]
        if check["kind"] == "Entry":
            modules[name] = check
            if "lane" in check:
                from wave_corrections import normalize
                accepted[name] = normalize(script)
                if "\nK:Enchant:" in script:
                    reviewed_auras[name] = (check["trigger"], name in {
                        "Briar Shield", "Crackling Club", "Curiosity", "Dawn's Reflection", "Keen Sense",
                        "Elder Mastery", "Necromantic Thirst", "One with Nature", "Ophidian Eye", "See Red",
                        "Maniacal Rage", "Seton's Desire", "Taste for Mayhem", "Aboshan's Desire",
                        "Kamahl's Desire", "Protective Bubble",
                        "Squire's Devotion", "Undying Rage", "Wolfkin Bond", "Astral Wingspan",
                        "Cartouche of Zeal", "Ephara's Enlightenment", "Faith Unbroken",
                        "Fool's Demise", "Hammerhand", "Lofty Dreams", "Mantle of Leadership", "Mantle of the Wolf"})
        if check["kind"] == "Modular":
            modules[name] = check
            if check["event"] == "pairs167" and check["target"] == "aura":
                reviewed_auras[name] = (check["trigger"],check["good"])
            if check["event"] == "pairs168":
                import pairs168
                if "good" in check:
                    reviewed_auras[name] = (check["trigger"], check["good"])
            if check["event"] == "search_wave":
                import search_wave
                accepted[name] = search_wave.normalize(script, check)
            if name=="Wurmskin Forger":
                # The pinned target slot defaults to one despite the three-way division.
                accepted[name]=script.replace("DividedAsYouChoose$ 3", "DividedAsYouChoose$ 3 | TargetMax$ 3")
            if check.get("randomDiscard"):
                # Older scripts put "random" in the label, which otherwise asks for a chosen card.
                accepted[name] = re.sub(r"Discard<([12])/Card/(?:random|card at random)>",
                                        r"Discard<\1/Random>", script)
            if check.get("event")=="land_mana":
                from land_mana import normalize
                accepted[name]=normalize(script)
            if name=="Arena of Glory":
                # The pinned source omits its second activated mana ability.
                accepted[name]=script.replace("Oracle:", "A:AB$ Mana | Cost$ R T Exert<1/CARDNAME> | Produced$ R | Amount$ 2 | AddsKeywords$ Haste | AddsKeywordsValid$ Creature | AddsKeywordsUntil$ UntilEOT | SpellDescription$ Add {R}{R}.\nOracle:")
            if name=="Hall of the Bandit Lord":
                # The haste granted by this land has no duration.
                accepted[name]=script.replace(" | AddsKeywordsUntil$ UntilEOT", "")
            if check.get("target")=="Fogey":
                # Legacy Summon type line. Only convert the hash-pinned source.
                accepted[name]=script.replace("Types:Summon Dinosaur","Types:Creature Dinosaur")
            if check.get("target")=="ArtifactCycle":
                # Sojourner's Companion searches for an artifact LAND.
                accepted[name]=script.replace("K:TypeCycling:Artifact:2","K:TypeCycling:Land.Artifact:2")
            if check.get("event")=="zone_windows" and check["target"]=="Assign":
                # The assignment permission belongs to the controller.
                rule="You assign combat damage of each creature attacking you."
                accepted[name]=script.replace("\nK:"+rule+"\n","\nS:Mode$ Continuous | Affected$ You | AddKeyword$ "+rule+"\n")
            if check.get("target")=="Bottom":
                # This ability affects its controller, not the artifact itself.
                accepted[name]=script.replace("\nK:You draw cards from the bottom of your library instead of the top of your library.\n",
                                              "\nS:Mode$ DrawFromBottom | ValidPlayer$ You\n")
            if check.get("event")=="costed_mana":
                # A source paying {T} cannot also pay the second tap.
                accepted[name] = script.replace("T tapXType<1/Permanent>", "T tapXType<1/Permanent.Other>").replace(
                    "T tapXType<1/Creature.untapped/", "T tapXType<1/Creature.Other+untapped/")
            if check.get("mixed"):
                # The pinned Smokebraider script says Any (one shared color).
                # Its Oracle specifies any combination, like Flamebraider.
                accepted[name] = script.replace("Produced$ Any | Amount$ 2 |", "Produced$ Combo Any | Amount$ 2 |")
    for name, sources in scripts.items():
        if len(sources) != 1 or name not in zh:
            continue
        script = sources[0]
        if modules.get(name, {}).get("kind") == "Entry":
            continue
        rule = None
        if "SVar:TrigSearch:DB$ ChangeZone " in script and (search := entry_search(script)):
            script, rule = search
        elif "DB$ PutCounter " in script:
            rule = growth_trigger(script)
        elif "K:Prowess" in script or "DB$ Pump | Defined$ Self" in script:
            rule = trigger_boost(script, PUMP_KW)
        if rule:
            accepted[name] = script
            self_triggers[name] = rule
    generators = {name: spec for name, texts in scripts.items()
                  if len(texts) == 1 and name in zh and ("TokenScript$ " in texts[0] or "$ Investigate" in texts[0])
                  and (spec := token_family(texts[0], tokens) or artifact_token_family(texts[0], tokens)
                       or counter_token_family(texts[0], tokens))}
    for name, check in modules.items():
        if check["event"] == "pairs168":
            for key in re.findall(r"TokenScript\$ (\w+)", accepted[name]):
                label, mask, keywords = pairs168.TOKENS[key]
                generators[name] = (key, tokens[key].strip(), label, mask, keywords, check["trigger"])
        if check["event"] == "flashback_spell":
            import flashback_spells
            if check["target"] in flashback_spells.TOKENS or check["target"] in flashback_spells.MAKERS:
                generators[name] = flashback_spells.generator(check, tokens)
        if check.get("tokenTemplate"):
            from token_events import generator, preview_template
            parent = accepted[name]
            if check["event"] != "scenarios171" or preview_template(parent, tokens) != check["tokenTemplate"]:
                raise ValueError("Inconsistent token metadata: "+name)
            generators[name] = generator(check["tokenTemplate"], tokens, check)
        if check["event"] == "token_event":
            from token_events import generator
            generators[name] = generator(name, tokens, check)
        if check["event"] == "review165":
            import review165
            if name in review165.TOKENS:
                key,label,mask=review165.TOKENS[name]
                generators[name]=(key,tokens[key].strip(),label,mask,"",check["trigger"])
        if check["event"] == "repeat_token":
            from repeat_token import generator
            generators[name] = generator(name, tokens, check)
        if check.get("target") in ("Angels", "SpawnCast", "Sokenzan"):
            key, label = {"Angels": ("w_4_4_angel_warrior_flying","天使战士"),
                          "SpawnCast": ("c_0_1_eldrazi_spawn_sac","奥札奇后裔"),
                          "Sokenzan": ("c_1_1_spirit","精怪")}[check["target"]]
            generators[name]=(key,tokens[key].strip(),label,2,"",check["trigger"])
        if check.get("target") in {"ForestWolf", "CatAttach", "PowerSap"}:
            key, label, color, subtype, pt, mask = {
                "ForestWolf": ("g_2_2_wolf", "狼", "green", "Wolf", "2/2", 16),
                "CatAttach": ("w_2_2_cat", "猫", "white", "Cat", "2/2", 1),
                "PowerSap": ("g_1_1_saproling", "腐生物", "green", "Saproling", "1/1", 16),
            }[check["target"]]
            script = tokens[key].strip()
            if script.splitlines() != [f"Name:{subtype} Token", "ManaCost:no cost", f"Colors:{color}",
                                        f"Types:Creature {subtype}", f"PT:{pt}", "Oracle:"]:
                raise ValueError(f"Recheck {key}")
            generators[name] = (key, script, label, mask, "", check["trigger"])
        if check.get("target")=="InvokeAngel":
            key="w_4_4_angel_flying"
            script=tokens[key].strip()
            if "PT:4/4" not in script or "K:Flying" not in script:
                raise ValueError("Unexpected Angel definition")
            generators[name]=(key,script,"天使",1,"飞行",check["trigger"])
        if check.get("target") in {"CatchUp", "Satchel", "Captain", "Krenko", "Birth"}:
            key, label, color, subtype, mask = {
                "Krenko": ("r_1_1_goblin", "鬼怪", "red", "Goblin", 8),
                "Birth": ("r_1_1_elemental", "元素", "red", "Elemental", 8),
                "Captain": ("w_1_1_soldier", "士兵", "white", "Soldier", 1),
                "CatchUp": ("w_1_1_soldier", "士兵", "white", "Soldier", 1),
                "Satchel": ("g_1_1_saproling", "腐生物", "green", "Saproling", 16),
            }[check["target"]]
            script = tokens[key].strip()
            if script.splitlines() != [f"Name:{subtype} Token", "ManaCost:no cost", f"Colors:{color}",
                                        f"Types:Creature {subtype}", "PT:1/1", "Oracle:"]:
                raise ValueError(f"Recheck {key}")
            generators[name] = (key, script, label, mask, "", check["trigger"])
        if check.get("target") == "DiscardZombie":
            key = "b_2_2_zombie"
            script = tokens[key].strip()
            if script.splitlines() != ["Name:Zombie Token", "ManaCost:no cost", "Colors:black",
                                       "Types:Creature Zombie", "PT:2/2", "Oracle:"]:
                raise ValueError(f"Recheck {key}")
            generators[name] = (key, script, "灵俑", 4, "", check["trigger"])
        if check.get("target")=="Mobilize":
            key="r_1_1_warrior"
            script=tokens[key].strip()
            if script.splitlines()!=["Name:Warrior Token","ManaCost:no cost","Colors:red",
                                     "Types:Creature Warrior","PT:1/1","Oracle:"]:
                raise ValueError("Unexpected Warrior definition")
            generators[name]=(key,script,"战士",8,"",check["trigger"])
        if check.get("target")=="Afterlife":
            key="wb_1_1_spirit_flying"
            script=tokens[key].strip()
            if script.splitlines()!=["Name:Spirit Token","ManaCost:no cost","Colors:white,black",
                                     "Types:Creature Spirit","PT:1/1","K:Flying","Oracle:Flying"]:
                raise ValueError("Unexpected Spirit definition")
            generators[name]=(key,script,"精怪",5,"飞行",check["trigger"])
        if check.get("target")=="Fabricate":
            key="c_1_1_a_servo"
            script=tokens[key].strip()
            if script.splitlines()!=["Name:Servo Token","ManaCost:no cost","Colors:colorless",
                                     "Types:Artifact Creature Servo","PT:1/1","Oracle:"]:
                raise ValueError("Unexpected Servo definition")
            generators[name]=(key,script,"自动机",0,"",check["trigger"])
    accepted.update({name: scripts[name][0] for name in generators})
    for name, check in modules.items():
        if check.get("event") == "review165":
            import review165
            accepted[name]=review165.runtime(name,accepted[name])
        if check.get("event") == "dig_wave":
            from dig_wave import runtime
            accepted[name] = runtime(accepted[name], check)
        if check.get("event") == "play_entry" and 14376 <= check.get("fixture", 0) < 14895:
            from aurora_corrections import corrected
            accepted[name] = atlas_profiles.runtime(name, corrected(name, accepted[name]))
        if name == "Tezzeret, Cruel Machinist" and check.get("event") == "play_entry":
            accepted[name] = accepted[name].replace("Oracle:", "A:AB$ ChangeZone | Cost$ SubCounter<7/LOYALTY> | Planeswalker$ True | Ultimate$ True | Origin$ Hand | Destination$ Battlefield | ChangeType$ Card | ChangeNum$ X | FaceDown$ True | FaceDownSetType$ Artifact & Creature | FaceDownPower$ 5 | FaceDownToughness$ 5 | SpellDescription$ Put any number of cards from your hand onto the battlefield face down. They're 5/5 artifact creatures.\nSVar:X:PlayerCountPropertyYou$CardsInHand\n" + "Oracle:")
        if name == "Rhythm of the Wild" and check.get("event") == "play_entry":
            accepted[name] = accepted[name].replace(" | AffectedZone$ Stack | AddKeyword$ Riot", " | AddKeyword$ Riot")
        if name == "Form of the Stax Player" and check.get("event") == "play_entry":
            accepted[name] = accepted[name].replace("Names$ Aven Mindcensor", "Choices$ Aven Mindcensor").replace(" | Zone$ Battlefield | TokenCard$", " | AtRandom$ True | Zone$ Battlefield | TokenCard$")
        if name == "Bothersome Quasit" and check.get("event") == "play_entry":
            accepted[name] = accepted[name].replace("ValidAttacker$ Creature.OppCtrl+IsGoaded", "ValidBlocker$ Creature.OppCtrl+IsGoaded")
        if check.get("target") == "library_window":
            # Only the chosen creature is revealed, not every card looked at.
            accepted[name] = accepted[name].replace(" | Reveal$ True | ChangeNum$ 1", " | ChangeNum$ 1")
        if check.get("target") == "library_ambition":
            # A search for an unrestricted number of cards must find all
            # available up to the requested number. Use SA's advanced search.
            accepted[name] = accepted[name].replace("ChangeType$ Card |", "ChangeType$ Card | NoReveal$ True | Mandatory$ True |")
        if check.get("target") == "limit_odds":
            from token_events import opponent_creature_minimum
            accepted[name] = opponent_creature_minimum(accepted[name])
        if check.get("target") in ("payment_evangel", "payment_cohort", "payment_priest"):
            from token_events import reserve_tap_source
            accepted[name] = reserve_tap_source(accepted[name])
        if check.get("target") in ("quantity_humans", "quantity_wall", "quantity_exile", "payment_dead", "make_cats", "make_vampire"):
            from token_events import grouped_expiry
            accepted[name] = grouped_expiry(accepted[name], check["target"])
    # Keep secondary faces out of the deck index. They only exist on the
    # physical card after a successful specialization.
    specialized = []
    import viconia
    laezel = "Lae'zel, Githyanki Warrior"
    wyll = "Wyll, Pact-Bound Duelist"
    if wyll in modules:
        # The immediate trigger must remember the reanimated creature, not the sacrifice.
        scripts = dict(scripts)
        face = "Wyll of the Celestial Pact"
        body, = scripts[face]
        head, effects = body.split("SVar:DBHaste:", 1)
        scripts[face] = [head + "SVar:DBHaste:" + effects.replace("$ Remembered", "$ DirectRemembered")]
    if laezel in modules:
        # The pinned SA revision has no blue specialization.
        scripts = dict(scripts)
        scripts["Lae'zel, Illithid Thrall"] = [Path(__file__).with_name("peak_illithid.txt").read_text(encoding="utf-8")]
    gut = "Gut, Fanatical Priestess"
    gale = "Gale, Conduit of the Arcane"
    rasaad = "Rasaad, Monk of Selûne"
    skanos = "Skanos, Dragon Vassal"
    sarevok = "Sarevok the Usurper"
    ambergris = "Ambergris, Citadel Agent"
    merged_hashes={viconia.NAME:"05096f7c5b7e56a69b7b4e872260e5cc1296039f1bff5639ecbbcf6c4245458f","Jaheira, Harper Emissary":"f6ff139d8af98efbabe420437ed9e9381e7973e0f4cfef94a60ddf693a867f1b","Karlach, Raging Tiefling":"52e4f1b7b6e15a924a48f4b90bba41a4e293a856013492812d5b7304e8b72d2a","Wilson, Bear Comrade":"d1cad2382d428de3871aff8eb2cf7839b938f97779b44c05bdc74858c4a1e446"}
    rules={}
    for line in (ASSETS/"CardTranslations/zh-CN.txt").read_text(encoding="utf-8-sig").splitlines():
        fields=line.split("|")
        if len(fields)>=4 and fields[0].startswith(("Jaheira, ","Karlach, ","Wilson, ","Viconia, ","Ambergris, ","Gale, ","Rasaad, ","Skanos, ","Sarevok, ","Gut, ","Klement, ","Alora, ","Lae'zel, ","Wyll of the ")):
            rules[fields[0]]=fields[3]
    # Preserve play_entry evidence while routing repeatable costs and hand
    # abilities to their existing specialized menus.
    for name, target, price in ((laezel, "Specialize", "1"),
                                (wyll, "Specialize", "2"),
                                (ambergris, "Specialize", "3"),
                                (gale, "Specialize", "2"),
                                (rasaad, "Specialize", "5"),
                                (skanos, "Specialize", "4"),
                                (sarevok, "Specialize", "3"),
                                ("Roadkill Rodney", "Squad", "3"),
                                ("Ninja of the Deep Hours", "Ninjutsu", "1 U"),
                                ("Silent-Blade Oni", "Ninjutsu", "4 U B"),
                                ("Spring-Leaf Avenger", "Ninjutsu", "3 G"),
                                ("Dimir Infiltrator", "Transmute", "1 U B")):
        if name in modules and modules[name].get("target") in ("trigger201", "trigger200", "trigger199", "trigger198", "trigger197", "arrival198", "arrival197", "arrival196", "trigger191", "trigger193", "static193", "trigger194", "trigger195", "trigger196", "static194", "static195", "static196"):
            if f"K:{target}:{price}" not in accepted[name].splitlines():
                raise ValueError(f"Recheck optional cost for {name}")
            modules[name] = dict(modules[name], target=target, cost=price)
    alora = "Alora, Rogue Companion"
    merged_hashes[laezel] = "f688ef47d16c864c8f429399f12d8b3e78012678ffd962dfafbd3acceafce031"
    merged_hashes[wyll] = "526a4830d443bf3941f91dbf1accd93bc2c8bd6b0f074133c8ab46060da67980"
    merged_hashes[alora] = "255169f9f695d28864b8341eba09ea31ed23c37da109db6a20be05627bcc2a6c"
    klement = "Klement, Novice Acolyte"
    merged_hashes[klement] = "8398e875e7d1fc6a75bc9d25e72472a2179b65c0d16c3a051b38542e44b57264"
    merged_hashes[gut] = "56a047f1ce247910bb30e543c4ad1b0cd2272f56de75c502779d81bb02936688"
    merged_hashes[gale] = "02eff9ced394951b3e00fe8ab0e1b2df5edbcaa20d68d710487c811163bf5955"
    merged_hashes[skanos] = "65a44eb7e220d03623b50ac2dc0a1018a817fca6d83bc0b60c39f189d25126d8"
    merged_hashes[sarevok] = "f4a5acaaa96a145935694558483f55e7dda2f2283e22d3472225f69a01bbe27a"
    merged_hashes[rasaad] = "420949fc109350e1ab35ada6554ee0377b973a79a87c3b199b9675d784237c47"
    merged_hashes[ambergris] = "4c669e94e375ffa13fb54819ea6ee8f8ece1eae127f2337bfbea7ee009882fde"
    for name, check in modules.items():
        if check.get("target")!="Specialize":
            continue
        if name in table_profiles.cases():
            row = table_profiles.cases()[name]
            accepted[name] = row["script"]
            from modular import localized
            specialized.extend(table_profiles.specialize(row, zh, localized()))
            continue
        from prepare_specialize import assemble
        if name in (ambergris, gale, rasaad, skanos, sarevok, gut, klement, alora, laezel, wyll):
            from prepare_specialize import COLORS
            faces = ["Ambergris, Agent of " + s for s in ("Law","Progress","Tyranny","Destruction","Balance")]
            if name == alora:
                faces = ["Alora, Cheerful " + s for s in ("Mastermind", "Thief", "Assassin", "Swashbuckler", "Scout")]
            if name == klement:
                faces = ["Klement, " + s + " Acolyte" for s in ("Life","Knowledge","Death","Tempest","Nature")]
            if name == gut:
                faces = ["Gut, "+s+" Fanatic" for s in ("Zealous","Devious","Brutal","Furious","Bestial")]
            if name == gale:
                faces = ["Gale, "+s+" Conduit" for s in ("Holy","Temporal","Abyssal","Storm","Primeval")]
            if name == skanos:
                faces = ["Skanos, "+s+" Dragon Vassal" for s in ("White","Blue","Black","Red","Green")]
            if name == sarevok:
                faces = ["Sarevok, "+s+" Usurper" for s in ("Divine","Deceitful","Deadly","Ferocious","Mighty")]
            if name == rasaad:
                faces = ["Rasaad, "+s+" Monk" for s in ("Radiant","Dragon","Shadow","Warrior","Sylvan")]
            if name == laezel:
                faces = ["Lae'zel, Blessed Warrior", "Lae'zel, Illithid Thrall", "Lae'zel, Callous Warrior", "Lae'zel, Wrathful Warrior", "Lae'zel, Primal Warrior"]
            if name == wyll:
                faces = ['Wyll of the Celestial Pact', 'Wyll of the Elder Pact', 'Wyll of the Fiend Pact', 'Wyll of the Blade Pact', 'Wyll of the Fey Pact']
            pieces = [accepted[name].strip(), "AlternateMode:Specialize"]
            for color,face in zip(COLORS,faces,strict=True):
                body, = scripts[face]
                pieces.extend(["SPECIALIZE:" + color, body.strip()])
            merged = dict(faces=faces, script="\n".join(pieces)+"\n")
        else:
            merged=assemble(name,scripts)
        if hashlib.sha256(merged["script"].encode()).hexdigest()!=merged_hashes[name]:
            raise ValueError(f"Recheck specialize faces for {name}")
        accepted[name]=merged["script"]
        for code,face in zip("WUBRG",merged["faces"],strict=True):
            body=viconia.variant(code,face.split(", ",1)[1]) if name==viconia.NAME else scripts[face][0]
            specialized.append((name,face,zh[face],"Specialize"+code,body,rules[face]))
        if name=="Karlach, Raging Tiefling":
            key="w_2_2_knight"
            knight=tokens[key].strip()
            if knight.splitlines()!=["Name:Knight Token","ManaCost:no cost","Colors:white","Types:Creature Knight","PT:2/2","Oracle:"]:
                raise ValueError("Unexpected Knight definition")
            generators[name]=(key,knight,"骑士",1,"","派出一个2/2白色骑士衍生生物。")
    pumps = {name: spec for name, texts in scripts.items()
             if len(texts) == 1 and name in zh and "$ Pump " in texts[0]
             and (spec := pump_family(texts[0]))}
    pumps.update({name: spec for name, texts in scripts.items()
                  if len(texts) == 1 and name in zh and "$ PumpAll " in texts[0]
                  and (spec := group_pump_family(texts[0]))})
    pumps.update({name: spec for name, texts in scripts.items()
                  if len(texts) == 1 and name in zh and "$ PutCounter " in texts[0]
                  and (spec := put_counter_family(texts[0]))})
    accepted.update({name: scripts[name][0] for name in pumps})
    accepted.update(local)
    removals = {name: rule for name, texts in scripts.items()
                if len(texts) == 1 and name in zh and name not in accepted
                and (rule := removal_family(texts[0]))}
    accepted.update({name: scripts[name][0] for name in removals})
    activations = {name: spec for name, texts in scripts.items()
                   if len(texts) == 1 and name in zh and name not in accepted and "A:AB$ " in texts[0]
                   and (spec := sacrifice_ability(texts[0]) or activated_family(texts[0])
                        or self_regeneration(texts[0]))}
    activations.update({name: spec for name, texts in scripts.items()
                        if len(texts) == 1 and name in zh and name not in accepted and "K:Equip:" in texts[0]
                        and (spec := equipment_family(texts[0]))})
    accepted.update({name: scripts[name][0] for name in activations})
    auras = {name: spec for name, texts in scripts.items()
             if len(texts) == 1 and name in zh and (spec := aura_family(texts[0]))}
    auras.update(reviewed_auras)
    accepted.update({name: scripts[name][0] for name in auras})
    damage = {name: rule for name, texts in scripts.items()
              if len(texts) == 1 and name in zh and name not in accepted
              and "A:SP$ DealDamage " in texts[0] and (rule := scaling_damage(texts[0]))}
    accepted.update({name: scripts[name][0] for name in damage})
    for name, texts in scripts.items():
        if (len(texts) != 1 or name not in zh or name in accepted
                or not ("K:Convoke\n" in texts[0] or "K:Improvise\n" in texts[0])):
            continue
        base = tap_payment_base(texts[0])
        if not base:
            continue
        if spec := token_family(base, tokens):
            generators[name] = spec
        elif spec := pump_family(base) or group_pump_family(base):
            pumps[name] = spec
        elif rule := removal_family(base):
            removals[name] = rule
        elif not safe_family(base):
            continue
        accepted[name] = texts[0]
    modals = {name: spec for name, texts in scripts.items()
              if len(texts) == 1 and name in zh and "AlternateMode:Modal\n" in texts[0]
              and (spec := modal_land(texts[0], reviewed_front="landFace" in modules.get(name,{}))) and spec[1] in zh}
    for name, module in modules.items():
        if "landFace" in module and (name not in modals or modals[name][1] != module["landFace"]["name"]):
            raise ValueError(f"Missing or changed land face: {name}")
    # A back face is a choice on one physical card, never a second deck entry.
    accepted.update({name: scripts[name][0] for name in modals})
    # At the pinned SA revision "Spell" alone also matches battlefield cards
    # in a mixed-zone query. Only rewrite the exact script checked above.
    if "Sink into Stupor" in modals:
        accepted["Sink into Stupor"] = accepted["Sink into Stupor"].replace(
            "ValidTgts$ Spell.OppCtrl,", "ValidTgts$ Spell.inZoneStack+OppCtrl,")
    index = {}
    deferred = []
    seen = set()
    with (ASSETS / "CardSearch.jsonl").open(encoding="utf-8-sig") as stream:
        for line in stream:
            entry = json.loads(line)
            key, name = entry["key"], entry["name"]
            if key in seen or key in ORIGINAL and ORIGINAL[key] != name:
                raise ValueError(f"Conflicting printing: {key}")
            seen.add(key)
            if (key in reprints.REVERSIBLE or key in terra_profiles.VARIANTS.reversible) and entry["layout"] != "reversible_card":
                raise ValueError(f"Changed reversible printing layout: {key}")
            expected_layout = "modal_dfc" if name in modals else "normal"
            if name in modules and batch78.prototype(name, key):
                expected_layout = "prototype"
            if name in modules and name in atlas_profiles.cases():
                expected_layout = atlas_profiles.layout(name, key)
            if name in modules and name in mosaic_profiles.cases():
                expected_layout = mosaic_profiles.layout(name, key)
            if name in modules and name in eclipse_profiles.cases():
                expected_layout = eclipse_profiles.layout(name, key)
            if name in modules and name in table_profiles.cases():
                expected_layout = table_profiles.layout(name, key)
            elif name in modules and name in aligned_profiles.cases():
                expected_layout = aligned_profiles.layout(name, key)
            if name in modules and name in merge_profiles.cases():
                expected_layout = merge_profiles.layout(name, key)
            if entry["layout"] == expected_layout and name in accepted:
                index[key] = name
                continue
            if entry["layout"] != "normal":
                reason = "other_layout"
            elif name not in scripts:
                reason = "no_exact_name"
            elif len(scripts[name]) > 1:
                reason = "multiple_scripts"
            else:
                reason = "outside_batch"
            deferred.append((reason, name, key))
    index["MTGBU/19"] = "Treetop Recluse"
    for name, row in batch78.REVIEW.items():
        for key, reason in row["prints"].items():
            if name in modules and reason == "outside_search":
                if key in seen or key in index:
                    raise ValueError(f"Review catalog-only printing: {key}")
                index[key] = name
    with printing_catalog() as printings:
        reprints.admit_through(int(os.environ.get("MTGB_SA_BATCH", max(reprints.BATCHES))),
                               printings, accepted, index, seen, deferred)
        if terra_profiles.VARIANTS.review.keys() <= modules.keys():
            terra_profiles.VARIANTS.admit(printings, index, seen, deferred)
        if terra_profiles.cases().keys() <= modules.keys():
            atlas_profiles.admit_omen_reverses(printings, index, seen)
        if alchemy_profiles.cases().keys() & modules.keys():
            alchemy_profiles.admit(printings, modules, index, seen)
        if table_profiles.cases().keys() & modules.keys():
            table_profiles.admit(printings, modules, index, seen)
        if aligned_profiles.cases().keys() & modules.keys():
            aligned_profiles.admit(printings, modules, index, seen)
    reasons = Counter(reason for reason, _, _ in deferred)
    if not ORIGINAL.items() <= index.items() or not BASICS <= set(index.values()):
        raise ValueError("Lost a previous SA printing or basic land")
    # JSON strings are also Rust string literals for these printable, UTF-8 fields.
    def literal(s):
        if re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f]", s):
            raise ValueError("Invalid script character")
        return json.dumps(s, ensure_ascii=False)
    from modular import localized
    copy_rules = dict(localized())
    for name in modules.keys() & (aligned_profiles.cases().keys() | table_profiles.cases().keys()):
        copy_rules[name] = modules[name]["trigger"]
    for name in modules.keys() & atlas_profiles.cases().keys():
        copy_rules[name] = atlas_profiles.rules(name, copy_rules)
    if any(m["kind"] == "Entry" for m in modules.values()):
        if entry_profiles.support(scripts, tokens, zh, literal) != (HERE/"entry_support.rs").read_text(encoding="utf8"):
            raise ValueError("Generated card data or token script changed")
    defs = ["&["]
    supported = set(index.values())
    from zone_corrections import corrected
    for name in sorted(supported):
        accepted[name] = atlas_profiles.runtime(name, corrected(name, accepted[name]))
        accepted[name] = terra_profiles.runtime(name, accepted[name])
        if name in mosaic_profiles.cases():
            accepted[name] = mosaic_profiles.runtime(name, scripts[name][0])
        if name in eclipse_profiles.cases():
            accepted[name] = eclipse_profiles.runtime(name, scripts[name][0])
        if name in alchemy_profiles.cases():
            accepted[name] = alchemy_profiles.runtime(name, scripts[name][0])
        if name in table_profiles.cases():
            accepted[name] = table_profiles.cases()[name]["script"]
        if name in aligned_profiles.cases():
            accepted[name] = aligned_profiles.runtime(name, scripts[name][0])
        if name in merge_profiles.cases():
            accepted[name] = merge_profiles.runtime(name, scripts[name][0])
        front = accepted[name]
        modal = "None"
        if name in modals:
            front, back_name, front_land, life = modals[name]
            modal = ("Some(ModalLand { name: %s, zh: %s, front_land: %s, life: %d })"
                     % (literal(back_name), literal(zh[back_name]), json.dumps(front_land), life))
            if rule := removal_family(front):
                removals[name] = rule
        lines = [line for line in front.splitlines() if line]
        target = ""
        if name not in modules and len(lines) >= 7 and lines[-3].startswith("T:Mode$ ChangesZone") and "ValidTgts$ " in lines[-2]:
            target = targeted_entry(lines[-2].split(":DB$ ", 1)[1], lines[-3].split(" | TriggerDescription$ ")[1])
            if not target:
                raise ValueError(f"Missing target description for {name}")
        alt, payment = cast_cost(lines) or (False, "")
        if modules.get(name, {}).get("target") == "Prototype":
            alt = True
        draw, risk = mana_metadata(lines)
        token = "None"
        if name in generators:
            from token_events import token_literal
            token = "Some(" + token_literal(generators[name], tokens, literal) + ")"
        pump = "None"
        if name in pumps:
            label, targeted, delta, activation, attack = pumps[name]
            pump = ("Some(PumpSpec { text: %s, targeted: %s, delta: %s, cost: %s, attack: %s })"
                    % (literal(label), json.dumps(targeted), json.dumps(delta), literal(activation), json.dumps(attack)))
        ability = "None"
        if name in activations:
            effect, cost, text = activation_metadata(activations[name], lines)
            fixed, pick = split_sacrifice(activations[name][1])
            ability = ("Some(ActivatedSpec { effect: Activation::%s, sacrifices_source: %s, choose_sacrifice: %s, cost: %s, text: %s })"
                       % (effect, json.dumps("Sac<1/CARDNAME>" in fixed), json.dumps(bool(pick)), literal(cost), literal(text)))
        aura = "None"
        if name in modals and modules.get(name,{}).get("ops") == [["Aura",0,0]]:
            aura = f"Some(({literal(self_triggers[name])}, true))"
        elif modules.get(name, {}).get("target") in {"Web", "RegenAura"}:
            label = self_triggers[name].replace("结附于生物 ", "结附于生物。")
            good = modules[name]["target"] == "RegenAura"
            aura = f"Some(({literal(label)}, {json.dumps(good)}))"
        elif name in auras:
            label, good = auras[name]
            aura = f"Some(({literal(label)}, {json.dumps(good)}))"
        chain = "None"
        if name in modules:
            spec = modules[name]
            ops = ", ".join(f'({literal(op)}, {x}, {y})' for op,x,y in spec["ops"])
            labels = dict(spec.get("triggerTexts", {}))
            if name in atlas_profiles.cases() and atlas_profiles.cases()[name]["category"] == "adventure":
                labels.update(atlas_profiles.cast_labels(name, front, zh, localized()))
            texts=", ".join(f'({literal(k)}, {literal(v)})' for k,v in sorted(labels.items()))
            chain = ("Some(Chain { trigger_texts: &[" + texts + "], event: " + literal(spec["event"]) +
                     ", cost: " + literal(spec.get("cost","")) +
                     ", target: " + literal(spec.get("target","")) + ", ops: &[" + ops + "] })")
        defs.append("Printing { copy_rules: " + literal(copy_rules.get(name, "").replace("\\n", "\n")) + ", chain: " + chain + ", self_trigger: " + literal(self_triggers.get(name, "")) + ", aura: " + aura + ", damage: %s, activation: %s, modal: %s, removal: %s, pump: %s, token: %s, name: %s, zh: %s, script: %s, target_text: %s, payment: %s, alternate: %s, draw_activation: %s, mana_risk: %s }," % (
            literal(damage.get(name, "")), ability, modal, literal(removals.get(name, "")), pump, token, literal(name), literal(zh[name]), literal(duel_script(accepted[name])), literal(target), literal(payment), json.dumps(alt), draw, risk))
    write(destination.with_name("mtgb-cards.rs.faces"),"&[\n"+"\n".join(
        "SpecialFace{base:%s,name:%s,zh:%s,state:%s,script:%s,rules:%s}," % tuple(map(literal,row))
        for row in specialized)+"\n]")
    write(destination.with_name("mtgb-cards.rs.stickers"), sticker_catalog(scripts, zh, literal))
    support, materials = table_profiles.support(scripts, localized(), literal)
    write(destination.with_name("mtgb-cards.rs.variants"), support)
    write(destination.with_name("mtgb-cards.rs.materials"), materials)
    defs.append("]")
    write(destination.with_name("mtgb-cards.rs"), "\n".join(defs))
    # Keep individual cargo --test targets available, but link the locked
    # engine just once for the entire integration suite in build.ps1.
    modules = []
    for path in sorted((HERE / "tests").glob("*.rs")):
        if not path.stem.isidentifier():
            raise ValueError(f"Invalid Rust test module name: {path}")
        modules.append(f"#[path = {literal(path.resolve().as_posix())}] mod {path.stem};")
    if not modules:
        raise ValueError("Missing SA integration tests")
    write(destination.with_name("mtgb-cards.rs.tests"), "\n".join(modules) + "\n")
    rows = "".join(f"{key}\t{index[key]}\n" for key in sorted(index))
    write(destination.with_name("mtgb-printings.tsv"), rows)
    write(destination.with_name("mtgb-deferred.tsv"), "".join(
        f"{reason}\t{key}\t{name}\n" for reason, name, key in sorted(deferred)))
    result = dict(engine=rev, search_printings=len(seen), accepted=len(index),
                  modal_backs={n: spec[1] for n, spec in modals.items() if n in supported},
                  scripts=len(defs)-2, deferred=reasons, sha256=hashlib.sha256(rows.encode()).hexdigest())
    write(destination.with_name("mtgb-catalog-report.json"), json.dumps(result, indent=2))
    print(json.dumps(result))
    return scripts, tokens, local, zh
