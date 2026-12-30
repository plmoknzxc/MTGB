"""Non-targeted permanent growth. The locked SA script owns timing and resolution."""
import re

from evasion import COMBAT_KEYWORDS

_CAST = "SpellCast | ValidCard$ "
_YOU = " | ValidActivatingPlayer$ You"
_ENTER = "ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ "
_HEROIC = "Heroic — Whenever you cast a spell that targets this creature"
_HIT = "DamageDone | ValidSource$ Card.Self | ValidTarget$ Player | CombatDamage$ True"
_EVENTS = {
    "LifeGained | ValidPlayer$ You": "Whenever you gain life",
    _CAST + "Card.nonCreature" + _YOU: "Whenever you cast a noncreature spell",
    _CAST + "Instant,Sorcery" + _YOU: "Whenever you cast an instant or sorcery spell",
    _CAST + "Enchantment" + _YOU: "Whenever you cast an enchantment spell",
    _CAST + "Card" + _YOU + " | TargetsValid$ Card.Self": _HEROIC,
    "SpellCast" + _YOU + " | TargetsValid$ Card.Self": _HEROIC,
    _CAST + "Card" + _YOU + " | ActivatorThisTurnCast$ EQ2": "Whenever you cast your second spell each turn",
    _CAST + "Card": "Whenever a player casts a spell",
    _ENTER + "Land.YouCtrl": "Landfall — Whenever a land you control enters",
    _ENTER + "Creature.Other+YouCtrl": "Whenever another creature you control enters",
    _ENTER + "Artifact.Other+YouCtrl": "Whenever another artifact you control enters",
    _ENTER + "Angel.YouCtrl+Other": "Whenever another Angel you control enters",
    _ENTER + "Elf.Other": "Whenever another Elf enters",
    _HIT: "Whenever this creature deals combat damage to a player",
}
for subtype in ("Ally", "Human", "Zombie"):
    _EVENTS[_ENTER + subtype + ".Other+YouCtrl"] = f"Whenever another {subtype} you control enters"
for card in ("Card.YouOwn", "Card.YouCtrl"):
    _EVENTS["Drawn | ValidCard$ " + card] = "Whenever you draw a card"
    _EVENTS["Drawn | ValidCard$ " + card + " | Number$ 2"] = "Whenever you draw your second card each turn"


def growth_trigger(script):
    lines = script.strip().splitlines()
    if (len(lines) < 7 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or not re.fullmatch(r"Types:(?:Legendary |Artifact )?Creature [A-Za-z -]+", lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])):
        return
    keywords = [line.removeprefix("K:") for line in lines[4:-3]]
    if any(k not in COMBAT_KEYWORDS | {"Menace"} for k in keywords) or lines[4:-3] != ["K:" + k for k in keywords]:
        return
    match = re.fullmatch(r"T:Mode\$ (.+) \| Execute\$ (\w+) \| TriggerDescription\$ (.+)", lines[-3])
    if not match:
        return
    event, key, printed = match.groups()
    if event != _HIT:
        zone = " | TriggerZones$ Battlefield"
        if not event.endswith(zone):
            return
        event = event[:-len(zone)]
    prefix = _EVENTS.get(event)
    if not prefix:
        return
    if event == _ENTER + "Creature.Other+YouCtrl" and printed.startswith("Alliance — "):
        prefix = "Alliance — " + prefix
    effect = f"SVar:{key}:DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ "
    if not lines[-2].startswith(effect):
        return
    number = lines[-2][len(effect):]
    amount = {"1": "a +1/+1 counter", "2": "two +1/+1 counters", "3": "three +1/+1 counters"}.get(number)
    if not amount:
        return
    subject = "it" if event == _HIT else "this creature"
    if printed != f"{prefix}, put {amount} on {subject}.":
        return
    rules = lines[-1][7:].split("\\n")
    if rules.pop() != printed:
        return
    words = re.sub(r"\([^()]*\)", "", " ".join(rules)).lower().replace(",", " ").split()
    if words != " ".join(keywords).lower().split():
        return
    return f"在此生物上放置{number}个+1/+1指示物。"
