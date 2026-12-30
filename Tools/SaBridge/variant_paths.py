"""Derive fixture proposals from printed rules. No proposal grants runtime access."""
import re

ROUTES = {
    "Buyback:3": ("Buyback {3}", "buy"),
    "Retrace": ("Retrace", "retrace"),
    "Jump-start": ("Jump-start", "jump"),
}

EFFECTS = {
    "Destroy target enchantment.": "ench:destroy",
    "Destroy target artifact.": "artifact:destroy",
    "Return target permanent to its owner's hand.": "body:bounce",
    "Target creature can't attack this turn.": "body:noattack",
    "Target player draws a card.": "b:drawB1",
    "Target player discards a card.": "b:dropB1",
    "Draw a card.": "s:draw1",
    "Draw two cards.": "s:draw2",
    "Create a 1/1 white Soldier creature token.": "s:tk1.w_1_1_soldier",
    "Create two 1/1 white Kithkin Soldier creature tokens.": "s:tk2.w_1_1_kithkin_soldier",
    "Create a 3/3 green Beast creature token.": "s:tk1.g_3_3_beast",
}


def propose(script):
    header, _, printed = script.partition("Oracle:")
    lines = header.splitlines()
    if len(lines) < 4 or lines[2] not in ("Types:Instant", "Types:Sorcery"):
        return
    if sum(s.startswith("A:SP$") for s in lines) != 1 or any(
        s.startswith(("T:", "R:", "S:", "A:AB$")) for s in lines
    ):
        return
    name = re.escape(lines[0].removeprefix("Name:"))
    keywords = [s[2:] for s in lines if s.startswith("K:")]
    rules = [re.sub(r" \([^()]*\)$", "", s) for s in printed.strip().split(r"\n")]
    if not keywords and len(rules) == 3 and rules[0] == "Choose one —":
        if "A:SP$ Charm | Choices$ DBDamage,DBDestroy" not in lines:
            return
        damage = re.fullmatch(
            rf"• {name} deals ([1-9]) damage to target creature( with flying| or planeswalker)?\.", rules[1])
        if damage and rules[2] in ("• Destroy target artifact.", "• Destroy target artifact or enchantment."):
            who = "fly" if damage[2] == " with flying" else "body"
            return [f"mode0:{who}:dmg{damage[1]}", "mode1:artifact:destroy"]
        return
    if len(keywords) != 1 or keywords[0] not in ROUTES or len(rules) != 2:
        return
    label, route = ROUTES[keywords[0]]
    if rules.count(label) != 1:
        return
    rules.remove(label)
    text = rules[0]
    effect = EFFECTS.get(text)
    if m := re.fullmatch(rf"{name} deals ([1-9]) damage to any target\.", text):
        effect = f"b:loseB{m[1]}"
    elif m := re.fullmatch(r"Target creature gets \+([1-9])/\+([0-9])(?: and gains (flying|haste))? until end of turn\.", text):
        effect = f"body:p{m[1]}/{m[2]}" + ("," + m[3].capitalize() if m[3] else "")
    elif m := re.fullmatch(r"Target player loses ([1-9]) life and you gain (2) life\.", text):
        effect = f"b:loseB{m[1]},life{m[2]}"
    elif m := re.fullmatch(rf"Tap target creature\. {name} deals ([1-9]) damage to that creature's controller\.", text):
        effect = f"body:tap,loseB{m[1]}"
    if effect:
        return [route + ":" + effect]
