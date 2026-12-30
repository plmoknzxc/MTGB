"""Mandatory, untargeted self boosts that expire in cleanup."""
import re

from evasion import COMBAT_KEYWORDS


_ENTER = "ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ "
_CAST = "SpellCast | ValidCard$ "
_YOU = " | ValidActivatingPlayer$ You"
_PROWESS = "Whenever you cast a noncreature spell, this creature gets +1/+1 until end of turn."
PROWESS_LINES = ("Prowess", f"Prowess ({_PROWESS})")
PROWESS_EVENT = _CAST + "Card.nonCreature" + _YOU + " | TriggerZones$ Battlefield"
_EVENTS = {
    _ENTER + "Land.YouCtrl": "Landfall — Whenever a land you control enters",
    _ENTER + "Creature.Other+YouCtrl": "Whenever another creature you control enters",
    _ENTER + "Artifact.YouCtrl": "Whenever an artifact you control enters",
    _ENTER + "Artifact.Other+YouCtrl": "Whenever another artifact you control enters",
    _ENTER + "Artifact.YouCtrl+Other": "Whenever another artifact you control enters",
    _ENTER + "Enchantment.YouCtrl": "Constellation — Whenever an enchantment you control enters",
    _ENTER + "Artifact": "Whenever an artifact enters",
    _ENTER + "Creature.Red+Other+YouCtrl": "Whenever another red creature you control enters",
    _ENTER + "Creature.YouCtrl+withFlying": "Whenever a creature you control with flying enters",
    _ENTER + "Creature.YouCtrl+powerGE4": "Whenever a creature you control with power 4 or greater enters",
    _ENTER + "Creature.YouCtrl+Other+powerLE2": "Whenever another creature you control with power 2 or less enters",
    _ENTER + "Creature.Other+YouCtrl+powerLE2": "Whenever another creature you control with power 2 or less enters",
    _CAST + "Card.Black": "Whenever a player casts a black spell",
    _CAST + "Card.Blue": "Whenever a player casts a blue spell",
    _CAST + "Card.MultiColor" + _YOU: "Whenever you cast a multicolored spell",
    _CAST + "Card.cmcGE4" + _YOU: "Whenever you cast a spell with mana value 4 or greater",
    _CAST + "Spirit,Arcane" + _YOU: "Whenever you cast a Spirit or Arcane spell",
    _CAST + "Card" + _YOU + " | TargetsValid$ Card.Self":
        "Heroic — Whenever you cast a spell that targets this creature",
    _CAST + "Instant,Sorcery" + _YOU + " | TargetsValid$ Creature":
        "Repartee — Whenever you cast an instant or sorcery spell that targets a creature",
    _CAST + "Card.nonCreature" + _YOU: "Whenever you cast a noncreature spell",
    _CAST + "Instant,Sorcery" + _YOU: "Whenever you cast an instant or sorcery spell",
    _CAST + "Instant" + _YOU: "Whenever you cast an instant",
    _CAST + "Card | ValidActivatingPlayer$ Opponent": "Whenever an opponent casts a spell",
    "LifeGained | ValidPlayer$ You": "Whenever you gain life",
}
for subtype in ("Human", "Zombie", "Knight", "Villain"):
    _EVENTS[_ENTER + subtype + ".Other+YouCtrl"] = f"Whenever another {subtype} you control enters"
for who in ("Card.YouCtrl", "Card.YouOwn"):
    drawn = "Drawn | ValidCard$ " + who
    _EVENTS[drawn] = "Whenever you draw a card"
    for suffix in ("", " | ValidPlayer$ You"):
        _EVENTS[drawn + suffix + " | Number$ 2"] = "Whenever you draw your second card each turn"


def _keywords(lines, rules):
    words = [line.removeprefix("K:") for line in lines]
    if (any(not line.startswith("K:") for line in lines) or len(set(words)) != len(words)
            or set(words) - COMBAT_KEYWORDS - {"Menace"}):
        return False
    printed = re.sub(r" \([^()]*\)", "", ", ".join(rules))
    return printed.lower() == ", ".join(words).lower()


def trigger_boost(text, keyword_labels):
    lines = text.strip().splitlines()
    if (len(lines) < 6 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or not re.fullmatch(r"Types:(?:Legendary |Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])):
        return
    rules = lines[-1][7:].split("\\n")
    if lines[-2] == "K:Prowess":
        if (rules.pop() in PROWESS_LINES
                and _keywords(lines[4:-2], rules)):
            return "直到回合结束，此生物得+1/+1。"
        return
    match = re.fullmatch(r"T:Mode\$ (.+) \| Execute\$ (\w+) \| TriggerDescription\$ (.+)", lines[-3])
    if not match:
        return
    event, key, printed = match.groups()
    # Keep the printed trigger separate from SA's keyword-generated trigger.
    paired = lines[4:-3] == ["K:Prowess"]
    if paired:
        if event != PROWESS_EVENT or len(rules) != 2 or rules[0] not in PROWESS_LINES:
            return
    elif not _keywords(lines[4:-3], rules[:-1]):
        return
    zone = " | TriggerZones$ Battlefield"
    if event.count(zone) != 1:
        return
    event = event.replace(zone, "")
    prefix = _EVENTS.get(event)
    if not prefix:
        return
    if event == _ENTER + "Creature.Other+YouCtrl" and printed.startswith("Alliance — "):
        prefix = "Alliance — " + prefix
    if event == _ENTER + "Artifact.YouCtrl" and printed.startswith("Hyperphase Threshers — "):
        prefix = "Hyperphase Threshers — " + prefix
    effect = f"SVar:{key}:DB$ Pump | Defined$ Self | "
    if not lines[-2].startswith(effect):
        return
    props = {}
    for field in lines[-2][len(effect):].split(" | "):
        name, sep, value = field.partition("$ ")
        if not sep or not value or name in props:
            return
        props[name] = value
    if paired and props != {"KW": "Lifelink"}:
        return
    en, zh = [], []
    if "NumAtt" in props or "NumDef" in props:
        delta = [props.pop(k, "0") for k in ("NumAtt", "NumDef")]
        if any(not re.fullmatch(r"\+?[0-9]", n) for n in delta) or not any(map(int, delta)):
            return
        stats = "/".join(f"+{int(n)}" for n in delta)
        en.append("gets " + stats)
        zh.append("得" + stats)
    if "KW" in props:
        ability = props.pop("KW")
        label = "威吓" if ability == "Intimidate" else keyword_labels.get(ability)
        if not label:
            return
        en.append("gains " + ability.lower())
        zh.append("获得" + label + "异能")
    if props or not en:
        return
    expected = prefix + ", this creature " + " and ".join(en) + " until end of turn."
    if any(re.sub(r" \([^()]*\)$", "", s) != expected for s in (printed, rules[-1])):
        return
    return "直到回合结束，此生物" + "且".join(zh) + "。"
