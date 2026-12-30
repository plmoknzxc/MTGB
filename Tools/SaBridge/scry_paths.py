"""Derive diagnostic paths from independent printed text. Never approves cards."""
import re


def spell_path(script):
    lines = script.splitlines()
    if (len(lines) != 6 or not lines[0].startswith("Name:") or not lines[0][5:]
            or not lines[1].startswith("ManaCost:") or lines[2] not in ("Types:Sorcery", "Types:Instant")):
        return
    action, follow, oracle = lines[3:]
    if not (action.startswith("A:SP$ ") and action.split(" | ").count("SubAbility$ DBScry")==1
            and action.count("SubAbility$")==1
            and follow.startswith("SVar:DBScry:DB$ Scry | ScryNum$ ") and oracle.startswith("Oracle:")):
        return
    text = oracle[7:].replace(r"\n", " ").replace(lines[0][5:], "~")
    match = re.fullmatch(r"(.+)\. Scry ([12])\.(?: \((?:Look at the top |Damage and effects )[^()]+\))?", text)
    if not match:
        return
    main, amount = match.groups()
    if follow.partition("ScryNum$ ")[2].split(" | ")[0] != amount or "SubAbility$" in follow:
        return
    step = {
        "Draw a card": "s:draw1",
        "Destroy target creature": "x:destroy",
        "Destroy target artifact": "m:destroy",
        "Destroy target artifact or enchantment": "m:destroy",
        "Destroy target land": "l:destroy",
        "Destroy target creature with power 4 or greater": "x:destroy,large",
        "Return target creature to its owner's hand": "x:bounce",
        "Return target tapped creature to its owner's hand": "x:bounce,tappedonly",
        "Put target creature on top of its owner's library": "x:foetop",
        "Target creature gains indestructible until end of turn": "f:Indestructible",
        "Target player discards two cards": "b:dropB2",
        "All creatures get -2/-2 until end of turn": "s:shrinkall",
        "Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn": "x:steal",
    }.get(main)
    damage = re.fullmatch(r"~ deals ([1-9]) damage to (any target|target creature(?: or planeswalker)?)", main)
    if damage:
        step = ("b:loseB" if damage[2] == "any target" else "x:dmg") + damage[1]
    pump = re.fullmatch(r"Target creature gets ([+-]\d+)/([+-]\d+)(?: and gains (first strike|flying|haste))? until end of turn", main)
    if pump:
        step = f"f:p{int(pump[1])}/{int(pump[2])}"
        if pump[3]:
            step += "," + pump[3].title().replace(" ", "")
    if step:
        return f"sp:{step},scry{amount}"
