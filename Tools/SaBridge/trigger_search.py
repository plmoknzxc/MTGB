"""Single public find on entering. Keep the optional decision separate from failing to find."""
import re


FILTERS = {
    "Land.Basic": ("a basic land card", "基本地牌"),
    "Goblin": ("a Goblin card", "鬼怪牌"),
    "Aura": ("an Aura card", "灵气牌"),
    "Card.Myr": ("a Myr card", "秘耳牌"),
    "Card.Legendary": ("a legendary card", "传奇牌"),
    "Creature.cmcGE6": ("a creature card with mana value 6 or greater", "法术力值等于或大于6的生物牌"),
    "Creature.toughnessLE2": ("a creature card with toughness 2 or less", "防御力等于或小于2的生物牌"),
    "Creature.powerLE2": ("a creature card with power 2 or less", "力量等于或小于2的生物牌"),
    "Artifact.cmcLE1": ("an artifact card with mana value 1 or less", "法术力值等于或小于1的神器牌"),
    "Artifact.cmcEQ2": ("an artifact card with mana value 2", "法术力值为2的神器牌"),
    "Artifact.cmcEQ3": ("an artifact card with mana value 3", "法术力值为3的神器牌"),
    "Artifact.cmcGE6": ("an artifact card with mana value 6 or greater", "法术力值等于或大于6的神器牌"),
    "Artifact.cmcEQ4,Artifact.cmcEQ5": ("an artifact card with mana value 4 or 5", "法术力值为4或5的神器牌"),
    "Creature.withDefender": ("a creature card with defender", "具有守军异能的生物牌"),
    "Land.Basic,Card.Gate": ("a basic land card or Gate card", "基本地牌或门牌"),
}


def entry_search(script):
    lines = script.strip().splitlines()
    if (len(lines) not in (7, 8) or not lines[0].startswith("Name:")
            or not re.fullmatch(r"ManaCost:[1-6](?: [WUBRG])*", lines[1])
            or not re.fullmatch(r"Types:(?:Artifact )?Creature [A-Za-z -]+", lines[2])
            or not re.fullmatch(r"PT:[0-9]/[1-9]", lines[3])):
        return
    prefix = "Oracle:"
    if len(lines) == 8:
        if lines[4] not in ("K:First Strike", "K:Flying", "K:Vigilance", "K:Defender"):
            return
        prefix += lines[4][2:].capitalize() + r"\n"
    head = ("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | ")
    optional = lines[-3].startswith(head + "OptionalDecider$ You | ")
    if optional:
        head += "OptionalDecider$ You | "
    head += "Execute$ TrigSearch | TriggerDescription$ "
    find = "SVar:TrigSearch:DB$ ChangeZone | Origin$ Library | Destination$ Hand | ChangeType$ "
    if not lines[-2].startswith(find):
        return
    kind, *fields = lines[-2][len(find):].split(" | ")
    if (kind not in FILTERS or not fields or fields[0] != "ChangeNum$ 1"
            or len(set(fields)) != len(fields)
            or set(fields[1:]) - {"Reveal$ True", "Shuffle$ True", "Hidden$ True"}):
        return
    noun, zh = FILTERS[kind]
    pre = "When this creature enters, " + ("you may " if optional else "")
    rule = lines[-3].removeprefix(head)
    if (not lines[-3].startswith(head) or lines[-1] != prefix + rule or rule not in {
            pre + f"search your library for {noun}, reveal {obj}, put it into your hand, then shuffle."
            for obj in ("it", "that card")}):
        return
    # Legacy templates omit the flags even when the printed text requires both.
    lines[-2] = find + kind + " | ChangeNum$ 1 | Reveal$ True | Shuffle$ True"
    return "\n".join(lines), ("你可以" if optional else "") + f"从你的牌库中搜寻一张{zh}，展示并置于手上，然后洗牌。"
