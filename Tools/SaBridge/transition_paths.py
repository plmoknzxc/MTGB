"""Propose independent outcome tests from printed text. No admission authority."""

# A transition also fixes the amounts and valid targets in both test runners.
# Never match an unknown numeric variant by keyword alone.
SPELLS = {
    "Storm": {
        "Target creature gets +1/+2 until end of turn.": "h:buff",
        "Target player mills three cards.": "b:mill",
        "Create a 1/1 green Squirrel creature token.": "s:tk1.g_1_1_squirrel",
        "Create two 1/1 red Goblin creature tokens.": "s:tk2.r_1_1_goblin",
        "~ deals 1 damage to any target.": "b:burn",
        "Create a 4/4 green Beast creature token.": "s:tk1.g_4_4_beast",
        "~ deals 1 damage to target creature.": "h:damage",
        "Search your library for a basic land card, reveal that card, put it into your hand, then shuffle.": "s:fetch",
        "Return target permanent to its owner's hand.": "x:bounce",
        "Target player loses 2 life and you gain 2 life.": "b:drain",
        "Destroy target land.": "l:destroy",
        "You gain 3 life.": "s:gain",
    },
    "Rebound": {
        "Target creature gets +2/+2 until end of turn.": "h:buff",
        "Exile target creature you control, then return it to the battlefield under its owner's control.": "h:blink",
        "Creatures you control get +2/+1 until end of turn.": "s:anthem",
        "Create a 2/2 blue Djinn Monk creature token with flying.": "s:tk1.u_2_2_djinn_monk_flying",
        "~ deals 2 damage to any target.": "b:burn",
        "Create a 3/3 green Elephant creature token.": "s:tk1.g_3_3_elephant",
        "Target creature gets +2/+0 and gains deathtouch until end of turn.": "h:touch",
        "Return target nonland permanent to its owner's hand.": "x:bounce",
    },
}


def propose(script):
    lines = script.splitlines()
    if (len(lines) < 6 or lines[2] not in ("Types:Instant", "Types:Sorcery")
            or not lines[-1].startswith("Oracle:")):
        return
    rules = lines[-1][7:].split(r"\n")
    if len(rules) != 2:
        return
    keyword = rules[1].partition(" (")[0]
    rule = rules[0].replace(lines[0].removeprefix("Name:"), "~")
    branch = SPELLS.get(keyword, {}).get(rule)
    if not branch:
        return
    body = lines[3:-1]
    spells = [line for line in body if line.startswith("A:SP$ ")]
    if len(spells) != 1 or body.count("K:" + keyword) != 1 or "Cost$" in spells[0]:
        return
    extra = {"h:blink": 2, "b:drain": 1}.get(branch, 0)
    if len(body) != 2 + extra or sum(s.startswith("SVar:") for s in body) != extra:
        return
    if branch.startswith("s:tk"):
        key = branch.split(".")[1]
        amounts = [s[13:] for s in spells[0].split(" | ") if s.startswith("TokenAmount$ ")]
        if (amounts or ["1"]) != [branch[4]]:
            return
        if "TokenScript$ " + key + " |" not in spells[0]:
            return
    return [keyword.lower() + ":" + branch]
