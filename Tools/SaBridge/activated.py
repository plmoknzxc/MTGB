"""Check complete single-ability scripts before exposing them as SA actions."""
import re


_REMINDERS = {
    "Flying": "This creature can't be blocked except by creatures with flying or reach.",
    "Haste": "This creature can attack and {T} as soon as it comes under your control.",
    "Defender": "This creature can't attack.",
}
_NUMBERS = {"Draw": "NumCards", "Mill": "NumCards", "GainLife": "LifeAmount", "DealDamage": "NumDmg"}
_CARDS = ("", "a card", "two cards", "three cards", "four cards", "five cards",
          "six cards", "seven cards", "eight cards")
_TARGETS = {"Player": "target player", "Creature": "target creature", "Any": "any target"}
_SAC = "Sac<1/CARDNAME>"
SAC_CHOICES = {
    "Sac<1/Permanent>": ("a permanent", "一个永久物"),
    "Sac<1/Creature>": ("a creature", "一个生物"),
    "Sac<1/Artifact>": ("an artifact", "一个神器"),
    "Sac<1/Land>": ("a land", "一个地"),
    "Sac<1/Forest>": ("a Forest", "一个树林"),
    "Sac<1/Goblin>": ("a Goblin", "一个鬼怪"),
    "Sac<1/Goblin/Goblin>": ("a Goblin", "一个鬼怪"),
    "Sac<1/Zombie>": ("a Zombie", "一个灵俑"),
    "Sac<1/Beast>": ("a Beast", "一个野兽"),
    "Sac<1/Wall>": ("a Wall", "一个墙"),
    "Sac<1/Creature.Other/another creature>": ("another creature", "另一个生物"),
    "Sac<1/Artifact;Creature/artifact or creature>": ("an artifact or creature", "一个神器或生物"),
    "Sac<1/Artifact;Land/artifact or land>": ("an artifact or land", "一个神器或地"),
    "Sac<1/Permanent.nonLand/nonland permanent>": ("a nonland permanent", "一个非地永久物"),
    "Sac<1/Permanent.nonToken/nontoken permanent>": ("a nontoken permanent", "一个非衍生永久物"),
    "Sac<1/Permanent.token/token>": ("a token", "一个衍生物"),
    "Sac<1/Creature.withDefender/creature with defender>": ("a creature with defender", "一个具守军异能的生物"),
}


def split_sacrifice(cost):
    # Cost descriptions may contain spaces. Never split inside the brackets.
    mana, sep, args = cost.partition("Sac<")
    if sep and (not mana or mana.endswith(" ")) and sep + args in SAC_CHOICES:
        return mana.strip(), sep + args
    return cost, None


def _payment(cost, noun):
    cost, pick = split_sacrifice(cost)
    parts = cost.split()
    chunks = []
    if pick:
        chunks.append("Sacrifice " + SAC_CHOICES[pick][0])
    elif parts and parts[-1] == _SAC:
        parts.pop()
        chunks.append("Sacrifice this " + noun)
    if parts and parts[-1] == "T":
        parts.pop()
        chunks.append("{T}")
    if parts:
        if not re.fullmatch(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*", " ".join(parts)):
            return
        chunks.append("".join("{" + p + "}" for p in parts))
    return ", ".join(reversed(chunks))


def _peek(lines):
    # The only delayed effect here is the Bauble's one-shot upkeep draw.
    for header, cost, amount, payment, delayed in (
        (["ManaCost:0", "Types:Artifact"], "T Sac<1/CARDNAME>", 1, "{T}, Sacrifice this artifact", True),
        (["ManaCost:R", "Types:Creature Orc Rogue", "PT:1/1"], "T", 3, "{T}", False),
        (["ManaCost:U", "Types:Creature Merfolk Wizard", "PT:1/1"], "1 U", 1, "{1}{U}", False),
    ):
        top = "card" if amount == 1 else "three cards"
        rule = f"Look at the top {top} of target player's library."
        ability = f"A:AB$ PeekAndReveal | Cost$ {cost} | ValidTgts$ Player"
        if amount == 1:
            ability += " | TgtPrompt$ Select target player"
        ability += f" | Defined$ Targeted | PeekAmount$ {amount} | NoReveal$ True"
        extra = []
        if delayed:
            draw = "Draw a card at the beginning of the next turn's upkeep."
            rule += " " + draw
            ability += " | SubAbility$ DBDelay"
            extra = ["SVar:DBDelay:DB$ DelayedTrigger | Mode$ Phase | Phase$ Upkeep | NextTurn$ True"
                     " | Execute$ TrigDraw | TriggerDescription$ " + draw,
                     "SVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1"]
        if lines[1:] == header + [ability + " | SpellDescription$ " + rule] + extra + [
                f"Oracle:{payment}: {rule}"]:
            return "Peek", cost, amount, "Player"


def activated_family(script):
    """Return (SA effect, raw Cost, amount, target) only for audited shapes."""
    lines = script.strip().splitlines()
    if "A:AB$ PeekAndReveal " in script and re.fullmatch(r"Name:.+", lines[0]):
        return _peek(lines)
    if (len(lines) < 5 or not re.fullmatch(r"Name:.+", lines[0])
            or not re.fullmatch(r"ManaCost:(?:0|(?:[1-9]|[WUBRG])(?: [WUBRG])*)", lines[1])
            or not lines[-1].startswith("Oracle:") or not lines[-2].startswith("A:AB$ ")):
        return
    oracle = lines[-1][7:].split("\\n")
    if re.fullmatch(r"Types:(?:Artifact |Enchantment )?Creature [A-Za-z -]+", lines[2]):
        if not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]):
            return
        noun = "creature"
        keywords = lines[4:-2]
        if len(oracle) != len(keywords) + 1 or len(set(keywords)) != len(keywords):
            return
        for line, rule in zip(keywords, oracle):
            key = line.removeprefix("K:")
            if (not line.startswith("K:") or key not in _REMINDERS
                    or rule not in (key, f"{key} ({_REMINDERS[key]})")):
                return
    elif lines[2] in ("Types:Artifact", "Types:Artifact Book", "Types:Enchantment"):
        if len(lines) != 5 or len(oracle) != 1:
            return
        noun = lines[2][6:].split()[0].lower()
    else:
        return

    # Reject extra costs, restrictions and secondary effects, including duplicate fields.
    effect, *fields = lines[-2][6:].split(" | ")
    if effect not in _NUMBERS:
        return
    props = dict(f.split("$ ", 1) for f in fields if "$ " in f)
    if len(props) != len(fields):
        return
    cost = props.pop("Cost", "")
    payment = _payment(cost, noun)
    number = props.pop(_NUMBERS[effect], "")
    if not payment or not re.fullmatch(r"[1-9][0-9]?", number):
        return
    amount = int(number)
    target = ""
    if effect in ("Draw", "GainLife"):
        if props.pop("Defined", "You") != "You":
            return
    else:
        target = props.pop("ValidTgts", "")
        if target not in _TARGETS or (effect == "Mill" and target != "Player"):
            return
        prompt = "Select " + _TARGETS[target]
        if props.pop("TgtPrompt", prompt) != prompt:
            return

    if effect in ("Draw", "Mill"):
        if amount >= len(_CARDS):
            return
        rule = ("Draw " if effect == "Draw" else "Target player mills ") + _CARDS[amount] + "."
    elif effect == "GainLife":
        rule = f"You gain {amount} life."
    else:
        subject = "It" if _SAC in cost else "This " + noun
        rule = f"{subject} deals {amount} damage to {_TARGETS[target]}."

    prefix = props.pop("PrecostDesc", "")
    if prefix and (prefix != "Sleight of Hand —" or lines[0] != "Name:Tymora's Invoker"):
        return
    printed = (prefix + " " if prefix else "") + payment + ": " + rule
    if oracle[-1] != printed:
        return
    # Older scripts use CARDNAME or repeat the payment in SpellDescription.
    description = props.pop("SpellDescription", "").removeprefix(payment + ": ")
    if effect == "DealDamage":
        description = description.replace("CARDNAME deals ", subject + " deals ")
        if _SAC in cost:
            description = description.replace("This " + noun + " deals ", "It deals ")
    if props or description != rule:
        return
    return effect, cost, amount, target
