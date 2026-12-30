"""Exact single-effect combat spells and the sacrifice-on-target trigger."""
import re

FOG = "Prevent all combat damage that would be dealt this turn."
SACRIFICE = "When this creature becomes the target of a spell or ability, sacrifice it."
SCOPES = {
    "attacking": "Attacking creatures", "blocking": "Blocking creatures",
    "White+YouCtrl": "White creatures you control", "White": "White creatures",
    "Black": "Black creatures", "nonBlack": "Nonblack creatures",
    "nonWhite": "Nonwhite creatures", "nonArtifact": "Nonartifact creatures",
    "nonElf": "Non-Elf creatures",
}


def profile(script):
    if not any(s in script for s in ("A:SP$ Fog", "A:SP$ PumpAll", "T:Mode$ BecomesTarget")):
        return
    from modular import localized
    lines = script.strip().splitlines()
    if not re.fullmatch(r"ManaCost:(?:[1-4] )?[WUBRG](?: [WUBRG]){0,2}", lines[1]):
        return
    name = lines[0].removeprefix("Name:")
    creature = lines[2].startswith("Types:Creature ")
    x = y = 0
    keys = []
    if creature:
        if len(lines) not in (7, 8) or not re.fullmatch(r"PT:\d+/\d+", lines[3]):
            return
        keys = [line[2:] for line in lines[4:-3] if line in ("K:Flying", "K:Trample", "K:Defender")]
        if len(keys) != len(lines) - 7:
            return
        trigger = "T:Mode$ BecomesTarget | ValidTarget$ Card.Self | "
        suffix = "TriggerZones$ Battlefield | Execute$ TrigSac | TriggerDescription$ " + SACRIFICE
        if lines[-3] not in (trigger + suffix, trigger + "ValidSource$ SpellAbility | " + suffix):
            return
        if lines[-2] != "SVar:TrigSac:DB$ Sacrifice | Defined$ Self":
            return
        mode = "fragile"
        oracle = r"\n".join(keys + [SACRIFICE])
    elif len(lines) == 5 and lines[2] in ("Types:Instant", "Types:Sorcery"):
        if lines[3] == "A:SP$ Fog | SpellDescription$ " + FOG:
            mode, oracle = "fog", FOG
        else:
            effect, _, printed = lines[3].partition(" | SpellDescription$ ")
            match = re.fullmatch(r"A:SP\$ PumpAll \| ValidCards\$ Creature\.([A-Za-z+]+)"
                                 r"(?: \| NumAtt\$ ([+-]\d))?(?: \| NumDef\$ ([+-]\d))?", effect)
            if not match or match[1] not in SCOPES:
                return
            mode, x, y = match[1], int(match[2] or 0), int(match[3] or 0)
            oracle = f"{SCOPES[mode]} get {x:+}/{y:+} until end of turn."
            if printed != oracle or (x == y == 0):
                return
    else:
        return
    if lines[-1] != "Oracle:" + oracle:
        return
    label = localized().get(name, "").split(r"\n")[-1]
    if not re.search(r"[\u4e00-\u9fff]", label) or re.search("[a-zA-Z]{3,}", label):
        return
    return dict(kind="Modular", event="combat_window", target=mode, ops=[[mode, x, y]],
                keys=keys, trigger=label, creature=creature, lines=lines[1:4 if creature else 3])
