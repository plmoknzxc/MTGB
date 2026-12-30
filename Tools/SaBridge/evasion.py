"""Printed combat and targeting restrictions with no additional abilities."""
import re

COMBAT_KEYWORDS = {"Flying", "Vigilance", "Reach", "Defender", "Haste", "Lifelink",
                   "First Strike", "Double Strike", "Deathtouch", "Trample", "Flash"}
COLOR_PROTECTION = tuple("Protection from " + color for color in
                         ("white", "blue", "black", "red", "green", "each color"))
_SPECIAL = {"K:" + k: k for k in ("Hexproof", "Shroud", "Horsemanship", "Fear", "Intimidate", "Menace")}
_SPECIAL.update({"K:Landwalk:" + land: land + "walk"
                 for land in ("Plains", "Island", "Swamp", "Mountain", "Forest")})
_SPECIAL["K:CARDNAME can't block."] = "This creature can't block."
# Standalone restrictions are directional. Keep the selector, subject and
# complete printed sentence together; extra conditions require separate tests.
_BLOCK_LIMITS = {}
for subject in ("Card.Self", "Creature.Self"):
    prefix = "S:Mode$ CantBlockBy | "
    rule = "This creature can't be blocked."
    _SPECIAL[prefix + "ValidAttacker$ " + subject + " | Description$ " + rule] = rule
    rule = "This creature can block only creatures with flying."
    fields = ["ValidAttacker$ Creature.withoutFlying", "ValidBlocker$ " + subject]
    for order in (fields, fields[::-1]):
        _SPECIAL[prefix + " | ".join(order) + " | Description$ " + rule] = rule
    for blocker, restriction in {
        "Creature.powerGE3": "by creatures with power 3 or greater",
        "Creature.powerGE4": "by creatures with power 4 or greater",
        "Creature.powerLE2": "by creatures with power 2 or less",
        "Creature.withFlying": "by creatures with flying",
        "Creature.withoutFlying": "except by creatures with flying",
        "Creature.withoutFlying+withoutReach": "except by creatures with flying or reach",
        "Creature.nonWall+withoutFlying": "except by Walls and/or creatures with flying",
        "Creature.Wall": "by Walls",
        "Wall": "by Walls",
        "Creature.Dinosaur": "by Dinosaurs",
        "Creature.Artifact": "by artifact creatures",
        "Creature.nonBlack": "except by black creatures",
        "Creature.Black,Creature.Red": "by black and/or red creatures",
        "Creature.nonArtifact+nonWhite": "except by artifact creatures and/or white creatures",
        "Creature.nonArtifact+nonRed": "except by artifact creatures and/or red creatures",
    }.items():
        rule = f"This creature can't be blocked {restriction}."
        _BLOCK_LIMITS[f"{prefix}ValidAttacker$ {subject} | ValidBlocker$ {blocker} | Description$ {rule}"] = rule
    for attacker, restriction in {
        "Creature.powerGE2": "creatures with power 2 or greater",
        "Creature.Black": "black creatures",
        "Creature.Human": "Humans",
    }.items():
        rule = f"This creature can't block {restriction}."
        _BLOCK_LIMITS[f"{prefix}ValidAttacker$ {attacker} | ValidBlocker$ {subject} | Description$ {rule}"] = rule


def evasion_creature(lines):
    # The caller checks the name and fixed mana cost before this branch.
    if (len(lines) < 6 or not lines[-1].startswith("Oracle:")
            or not lines[2].startswith(("Types:Creature ", "Types:Artifact Creature ",
                                        "Types:Enchantment Creature "))
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3])):
        return False
    rules = lines[4:-1]
    protections = [line.removeprefix("K:Protection from ") for line in rules
                   if line.startswith("K:") and line[2:] in COLOR_PROTECTION]
    if protections:
        if len(set(rules)) != len(rules) or any(
                not line.startswith("K:") or line[2:] not in COMBAT_KEYWORDS and line[2:] not in COLOR_PROTECTION
                for line in rules):
            return False
        # Check the full printed list, including a second colour sharing "protection".
        expected = [line[2:].lower() for line in rules if line[2:] in COMBAT_KEYWORDS]
        expected.append("protection from " + " and from ".join(protections))
        printed = re.sub(r" \([^()]*\)", "", lines[-1][7:]).replace("\\n", ", ").lower()
        return ", ".join(expected) == printed
    if len(rules) == 1 and rules[0] in _BLOCK_LIMITS:
        return lines[-1] == "Oracle:" + _BLOCK_LIMITS[rules[0]]
    if len(set(rules)) != len(rules) or not any(line in _SPECIAL for line in rules):
        return False
    expected = []
    for line in rules:
        if line in _SPECIAL:
            expected.append(_SPECIAL[line].lower())
        elif line.startswith("K:") and line[2:] in COMBAT_KEYWORDS:
            expected.append(line[2:].lower())
        else:
            return False
    printed = re.sub(r" \([^()]*\)", "", lines[-1][7:]).replace("\\n", ";")
    return sorted(expected) == sorted(s.strip().lower() for s in re.split("[,;]", printed))
