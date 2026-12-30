"""Validate single-target damage spells whose amount SA determines on resolution."""
import re


_TARGETS = {
    "Any": ("any target", "任意一个目标"),
    "Player": ("target player", "目标牌手"),
    "Creature": ("target creature", "目标生物"),
    "Creature.tapped": ("target tapped creature", "目标已横置的生物"),
    "Creature.attacking": ("target attacking creature", "目标进行攻击的生物"),
    "Creature.attacking,Creature.blocking": ("target attacking or blocking creature", "目标进行攻击或阻挡的生物"),
    "Creature,Planeswalker": ("target creature or planeswalker", "目标生物或鹏洛客"),
    "Player,Planeswalker": ("target player or planeswalker", "目标牌手或鹏洛客"),
}
_COUNTS = {
    "Count$Valid Mountain.YouCtrl": ("Mountains you control", "由你操控的山脉"),
    "Count$Valid Land.YouCtrl": ("lands you control", "由你操控的地"),
    "Count$Valid Artifact.YouCtrl": ("artifacts you control", "由你操控的神器"),
    "Count$Valid Creature.YouCtrl": ("creatures you control", "由你操控的生物"),
    "Count$Valid Goblin.YouCtrl": ("Goblins you control", "由你操控的鬼怪"),
    "Count$Valid Creature.attacking": ("attacking creatures", "进行攻击的生物"),
    "Count$Valid Creature.attacking+YouCtrl": ("attacking creatures you control", "由你操控且进行攻击的生物"),
    "Count$Valid Permanent.Snow+YouCtrl": ("snow permanents you control", "由你操控的雪境永久物"),
    "Count$ValidGraveyard Artifact.YouOwn": ("artifact cards in your graveyard", "你坟墓场中的神器牌"),
    "TargetedPlayer$CardsInHand": ("cards in that player's hand", "该牌手的手牌"),
}

# Bind the complete X and helper expressions to their printed conditions.
# These strings are for validation and display only. Never evaluate the
# conditions from the casting snapshot, as players can still respond.
_CONDITIONS = {
    ("Count$Morbid.5.3",): (
        3, 5, r"\nMorbid — {name} deals 5 damage instead if a creature died this turn.",
        "本回合中有生物死去"),
    ("Count$Morbid.4.2",): (
        2, 4, " {name} deals 4 damage to that creature instead if a creature died this turn.",
        "本回合中有生物死去"),
    ("Count$Threshold.5.3",): (
        3, 5, r"\nThreshold — {name} deals 5 damage instead if there are seven or more cards in your graveyard.",
        "你坟墓场中有七张或更多牌"),
    ("Count$Delirium.6.2",): (
        2, 6, r"\nDelirium — {name} deals 6 damage instead if there are four or more card types among cards in your graveyard.",
        "你坟墓场中的牌有四种或更多牌张类别"),
    ("Count$Compare Y GE3.4.2", "SVar:Y:Count$Valid Artifact.YouCtrl"): (
        2, 4, r"\nMetalcraft — {name} deals 4 damage instead if you control three or more artifacts.",
        "你操控三个或更多神器"),
    ("Count$Compare Y EQ0.5.3", "SVar:Y:Count$ValidHand Card.YouOwn"): (
        3, 5, r"\nHellbent — {name} deals 5 damage instead if you have no cards in hand.",
        "你没有手牌"),
    ("Count$Compare Y GE2.3.2", "SVar:Y:Count$ValidGraveyard Instant.YouOwn,Sorcery.YouOwn"): (
        2, 3, r"\nSpell mastery — If there are two or more instant and/or sorcery cards in your graveyard, {name} deals 3 damage instead.",
        "你坟墓场中有两张或更多瞬间和／或法术牌"),
    ("Count$Compare Raid GE1.6.3", "SVar:Raid:Count$AttackersDeclared"): (
        3, 6, r"\nRaid — {name} deals 6 damage instead if you attacked this turn.",
        "你本回合中攻击过"),
    ("Count$Compare Y GE2.5.3", "SVar:Y:PlayerCountPropertyYou$CardsDrawn"): (
        3, 5, " If you've drawn two or more cards this turn, {name} deals 5 damage to that creature instead.",
        "你本回合中已抓过两张或更多牌"),
    ("Count$Compare Y GE1.4.1", "SVar:Y:Targeted$Valid Creature.White,Creature.Blue"): (
        1, 4, " If that creature is white or blue, {name} deals 4 damage to it instead.",
        "该生物为白色或蓝色"),
    ("Count$Compare Y GE1.5.3", "SVar:Y:Targeted$CardCounters.P1P1"): (
        3, 5, " If that creature has a +1/+1 counter on it, {name} deals 5 damage to it instead.",
        "该生物上有+1/+1指示物"),
}


def scaling_damage(text):
    lines = text.strip().splitlines()
    if (len(lines) not in (6, 7) or not re.fullmatch(r"Name:.+", lines[0])
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or lines[2] not in ("Types:Instant", "Types:Sorcery")
            or not lines[3].startswith("A:SP$ DealDamage | ")
            or not lines[4].startswith("SVar:X:") or not lines[-1].startswith("Oracle:")):
        return
    parts = lines[3].split(" | ")[1:]
    fields = dict(p.split("$ ", 1) for p in parts if "$ " in p)
    if len(fields) != len(parts):
        return
    target = fields.pop("ValidTgts", "")
    if target not in _TARGETS:
        return
    noun, zh = _TARGETS[target]
    prompt = "Select " + noun
    if fields.pop("TgtPrompt", prompt) != prompt:
        return
    name = lines[0][5:]
    oracle = lines[-1][7:]
    desc = fields.pop("SpellDescription", "").replace("CARDNAME", name).replace(" -- ", " — ")
    if desc != oracle.replace("\\n", " ") or fields != {"NumDmg": "X"}:
        return

    x = lines[4][7:]
    formula = (x, *lines[5:-1])
    if formula in _CONDITIONS:
        base, boosted, suffix, condition = _CONDITIONS[formula]
        if oracle == f"{name} deals {base} damage to {noun}." + suffix.format(name=name):
            return f"对{zh}造成{base}点伤害。如果{condition}，则改为造成{boosted}点伤害。"
        return
    if len(formula) != 1:
        return
    if x in _COUNTS:
        count, counted = _COUNTS[x]
        if oracle in (f"{name} deals damage to {noun} equal to the number of {count}.",
                      f"{name} deals damage equal to the number of {count} to {noun}."):
            return f"对{zh}造成伤害，其数量等同于{counted}数量。"
        return
    prefix = f"{name} deals X damage to {noun}, where X is "
    if x in ("Count$Domain", "Count$Domain/Plus.1"):
        add = x.endswith("/Plus.1")
        expected = "Domain — " + prefix + ("1 plus " if add else "") + "the number of basic land types among lands you control."
        if oracle == expected:
            extra = "加1" if add else ""
            return f"领土～对{zh}造成X点伤害，X为由你操控的地中基本地类别的数量{extra}。"
    if x == "Count$Valid Artifact.YouCtrl/Plus.3" and oracle == prefix + "3 plus the number of artifacts you control.":
        return f"对{zh}造成X点伤害，X为由你操控的神器数量加3。"
    for qualifier, owner, where in (("YouOwn+", "your graveyard", "你坟墓场"), ("", "all graveyards", "所有坟墓场")):
        if (x == f"Count$ValidGraveyard Card.{qualifier}named{name}/Plus.2"
                and oracle == prefix + f"2 plus the number of cards named {name} in {owner}."):
            return f"对{zh}造成X点伤害，X为{where}中与此咒语同名的牌数量加2。"
