"""Recognize single, reversible bonuses on the source creature only."""
import re

from evasion import COMBAT_KEYWORDS


_CONDITIONS = {
    "Metalcraft": "you control three or more artifacts",
    "Delirium": "there are four or more card types among cards in your graveyard",
    "Threshold": "there are seven or more cards in your graveyard",
}

_TURNS = {"PlayerTurn": "During your turn", "NotPlayerTurn": "During turns other than yours"}
_STATES = {
    "Card.Self+equipped": ("this creature is equipped", "it's equipped"),
    "Card.Self+enchanted": ("this creature is enchanted", "it's enchanted"),
    "Card.Self+counters_GE1_P1P1": ("this creature has a +1/+1 counter on it", "it has a +1/+1 counter on it"),
}

_PRESENCE = {
    "Artifact": "an artifact", "Enchantment": "an enchantment", "Gate": "a Gate",
    "Plains": "a Plains", "Island": "an Island", "Swamp": "a Swamp",
    "Mountain": "a Mountain", "Forest": "a Forest", "Land.Snow": "a snow land",
    "Land.nonBasic": "a nonbasic land", "Griffin.Creature": "a Griffin creature",
    "Creature.Artifact": "an artifact creature",
}
for kind in ("Human", "Bird", "Faerie", "Dragon", "Beast", "Dinosaur", "Giant",
             "Vampire", "Warrior", "Cleric", "Rogue"):
    _PRESENCE[kind] = "a " + kind
for colour in ("Blue", "Red", "White", "Black", "Green"):
    _PRESENCE["Creature." + colour] = "a " + colour.lower() + " creature"
    _PRESENCE["Permanent." + colour] = "a " + colour.lower() + " permanent"
for walker in ("Ajani", "Angrath", "Chandra", "Domri", "Dovin", "Garruk", "Liliana",
               "Rowan", "Teferi", "Tezzeret", "Vivien", "Yanling"):
    _PRESENCE["Planeswalker." + walker] = ("an " if walker.startswith("A") else "a ") + walker + " planeswalker"

_COUNTS = {
    ("Artifact.YouCtrl", "GE2"): "two or more artifacts",
    ("Artifact.YouCtrl", "GE3"): "three or more artifacts",
    ("Land.YouCtrl", "GE7"): "seven or more lands",
    ("Land.YouCtrl", "GE8"): "eight or more lands",
    ("Land.YouCtrl", "GE10"): "ten or more lands",
}


_ALTERNATIVES = {
    "Permanent.White+YouCtrl,Permanent.Black+YouCtrl": "a white or black permanent",
    "Permanent.Red+YouCtrl,Permanent.White+YouCtrl": "a red or white permanent",
    "Artifact.YouCtrl,Enchantment.YouCtrl": "an artifact or enchantment",
    "Merfolk.Other+YouCtrl,Island.YouCtrl": "another Merfolk or an Island",
    "Wolf.Other+YouCtrl,Werewolf.Other+YouCtrl": "another Wolf or Werewolf",
}


def _condition(fields):
    condition = fields.pop("Condition", None)
    if condition in _CONDITIONS:
        return condition + " — ", _CONDITIONS[condition]
    present = fields.pop("IsPresent", "")
    if condition is not None or not present:
        return None
    if "PresentCompare" in fields:
        counted = _COUNTS.get((present, fields.pop("PresentCompare")))
        if counted:
            prefix = "Metalcraft — " if counted == "three or more artifacts" else ""
            return prefix, "you control " + counted
        return None
    if present in _ALTERNATIVES:
        return "", "you control " + _ALTERNATIVES[present]
    kind, _, filters = present.partition(".")
    parts = filters.split("+")
    if parts[0] not in ("Other", "YouCtrl", "OppCtrl"):
        kind += "." + parts.pop(0)
    if kind not in _PRESENCE:
        return None
    noun = _PRESENCE[kind]
    if "Other" in parts:
        parts.remove("Other")
        noun = "another " + noun.partition(" ")[2]
    if parts not in (["YouCtrl"], ["OppCtrl"]):
        return None
    subject = "you control " if parts == ["YouCtrl"] else "an opponent controls "
    return "", subject + noun


def conditional_boost(lines):
    if (len(lines) < 6 or not lines[0].startswith("Name:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]\d?|[WUBRG])(?: [WUBRG])*", lines[1])
            or not re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])
            or not lines[-1].startswith("Oracle:")):
        return False
    if lines[-2].startswith("SVar:X:Count$Valid "):
        # Reduce only the predicate for comparison. SA executes the original
        # script, including its SVar reference, when evaluating the board.
        selector = lines[-2].removeprefix("SVar:X:Count$Valid ")
        ref = re.search(r" \| CheckSVar\$ X \| SVarCompare\$ (GE\d+) \| ", lines[-3])
        if (not ref or not re.fullmatch(r"[A-Za-z.+]+", selector) or "IsPresent$" in lines[-3]
                or "PresentCompare$" in lines[-3] or lines[-3].count("CheckSVar$") != 1):
            return False
        compare = "" if ref[1] == "GE1" else " | PresentCompare$ " + ref[1]
        normalized = lines[-3].replace(ref[0], f" | IsPresent$ {selector}{compare} | ")
        return _single(lines[4:-3], normalized, lines[-1][7:])
    if len(lines) >= 7 and lines[-3].startswith("S:"):
        # The two grants are independent. Require a matching oracle sentence
        # and an unambiguous presence test for each one, in printed order.
        printed = lines[-1][7:].split("\\n")
        if len(printed) < 2:
            return False
        for i, ability in enumerate(lines[-3:-1]):
            if not re.search(r" \| IsPresent\$ [A-Za-z.]+(?:\+YouCtrl|\.YouCtrl) \| ", ability):
                return False
            if not _single([] if i else lines[4:-3], ability,
                           printed[-1] if i else "\\n".join(printed[:-1])):
                return False
        return True
    return _single(lines[4:-2], lines[-2], lines[-1][7:])


def _single(base, ability, oracle):
    if len(set(base)) != len(base) or any(not k.startswith("K:") or k[2:] not in COMBAT_KEYWORDS for k in base):
        return False
    parts = ability.split(" | ")
    if len(parts) < 3 or parts[0] != "S:Mode$ Continuous" or not parts[1].startswith("Affected$ "):
        return False
    target = parts[1].removeprefix("Affected$ ")
    fields = {}
    for item in parts[2:]:
        key, sep, value = item.partition("$ ")
        if not sep or key in fields or not value:
            return False
        fields[key] = value
    if target != "Card.Self":
        if target not in _STATES or "IsPresent" in fields:
            return False
        fields["IsPresent"] = target
    if fields.get("Condition") in _TURNS:
        patterns = [_TURNS[fields.pop("Condition")] + ", this creature {}."]
    elif fields.get("IsPresent") in _STATES:
        before, after = _STATES[fields.pop("IsPresent")]
        patterns = ["As long as " + before + ", it {}.", "This creature {} as long as " + after + "."]
    else:
        condition = _condition(fields)
        if not condition:
            return False
        prefix, clause = condition
        patterns = [prefix + "This creature {} as long as " + clause + ".",
                    prefix + "As long as " + clause + ", this creature {}."]
    changes = []
    if "AddPower" in fields or "AddToughness" in fields:
        delta = [fields.pop(k, "0") for k in ("AddPower", "AddToughness")]
        if any(not re.fullmatch("[0-9]|10", n) for n in delta) or delta == ["0", "0"]:
            return False
        changes.append(f"gets +{delta[0]}/+{delta[1]}")
    if "AddKeyword" in fields:
        grants = fields.pop("AddKeyword").split(" & ")
        if (set(grants) - COMBAT_KEYWORDS - {"Menace", "Hexproof", "Shroud", "Indestructible"}
                or "Flash" in grants or len(grants) > 3 or len(set(grants)) != len(grants)):
            return False
        words = " and ".join(grants) if len(grants) <= 2 else ", ".join(grants[:2]) + ", and " + grants[2]
        changes.append("has " + words.lower())
    description = fields.pop("Description", "")
    if not changes or fields:
        return False
    effect = " and ".join(changes)
    def normalize(line):
        return re.sub(r"(?<=\.)\([^()]*\)$| \([^()]*\)", "", line)

    if normalize(description) not in [pattern.format(effect) for pattern in patterns]:
        return False
    printed = normalize(oracle).split("\\n")
    keywords = [k.strip().lower() for line in printed[:-1] for k in line.split(",")]
    return printed[-1] == normalize(description) and keywords == [k[2:].lower() for k in base]
