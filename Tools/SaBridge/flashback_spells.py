"""Fixed and additional-cost flashback spells. Keep the exact SA source and both payment paths."""
import csv
import hashlib
from pathlib import Path
import re


with Path(__file__).with_suffix(".tsv").open(encoding="utf8") as f:
    CASES = {row["name"]: row for row in csv.DictReader(f, delimiter="\t")}


# Format separate costs independently. The spell description on the stack
# must describe resolution, not the cost that has already been paid.
ALTERNATIVE = {
    "1 R Behold<3/Elemental>": "{1}{R}，请援三个元素",
    "R R Sac<X/Mountain>": "{R}{R}，牺牲X个山脉",
    "Sac<3/Creature>": "牺牲三个生物",
    "Sac<1/Mountain/Mountain>": "牺牲一个山脉",
    "tapXType<3/Creature.White>": "横置三个由你操控且未横置的白色生物",
    "tapXType<3/Creature>": "横置三个由你操控且未横置的生物",
    "tapXType<1/Creature.White+untapped/untapped white creature you control>":
        "横置一个由你操控且未横置的白色生物",
}
ADDITIONAL = {
    "make_cobble": "牺牲任意数量的生物",
    "discard_draw": "弃一张牌",
    "sac_exile": "牺牲一个非地永久物",
    "sac_draw": "牺牲一个神器或生物",
    "tap_exile": ALTERNATIVE["tapXType<3/Creature.White>"],
}
TOKENS = {
    "life_squirrel": ("g_1_1_squirrel", "松鼠", 16, "Squirrel", "green", "1/1"),
    "tap_spirit": ("rw_2_2_spirit", "精怪", 9, "Spirit", "red,white", "2/2"),
    "tap_bird": ("w_1_1_bird_flying", "鸟", 1, "Bird", "white", "1/1"),
}


with Path(__file__).with_name("flashback_tokens.tsv").open(encoding="utf8") as f:
    MAKERS = {row["kind"]: row for row in csv.DictReader(f, delimiter="\t")}


def generator(check, tokens):
    if maker := MAKERS.get(check["target"]):
        key = maker["key"]
        token = tokens[key].strip()
        if hashlib.sha256(token.encode()).hexdigest() != maker["sha256"]:
            raise ValueError("Recheck flashback template " + key)
        return key, token, maker["label"], int(maker["colors"]), maker["rules"], check["trigger"]
    key, label, mask, kind, colors, pt = TOKENS[check["target"]]
    script = tokens[key].strip()
    bird = kind == "Bird"
    expected = [f"Name:{kind} Token", "ManaCost:no cost", "Colors:" + colors,
                "Types:Creature " + kind, "PT:" + pt]
    if script.splitlines() != expected + (["K:Flying", "Oracle:Flying"] if bird else ["Oracle:"]):
        raise ValueError("Recheck flashback token " + key)
    return key, script, label, mask, "飞行" if bird else "", check["trigger"]


def profile(script):
    from modular import localized
    name = script.partition("\n")[0].removeprefix("Name:")
    entry = CASES.get(name)
    if not entry or entry["sha256"] != hashlib.sha256(script.encode()).hexdigest():
        return
    lines = script.splitlines()
    price, = [line[12:] for line in lines if line.startswith("K:Flashback:")]
    text, sep, suffix = localized()[name].rpartition("\\n")
    cost = ADDITIONAL.get(entry["case"])
    if cost:
        prefix = cost + "，以作为施放此咒语的额外费用。\\n"
        if not text.startswith(prefix):
            raise ValueError("Recheck additional cost for " + name)
        text = text[len(prefix):]
    if entry["case"] == "copy_photo":
        condition = r"如果此咒语以由你操控的永久物为目标，则你可以将它视同具有闪现异能地来施放。\n"
        if not text.startswith(condition):
            raise ValueError("Recheck conditional flash")
        text = text[len(condition):]
    if maker := MAKERS.get(entry["case"]):
        if set(re.findall(r"TokenScript\$ (\w+)", script)) != {maker["key"]}:
            raise ValueError("Wrong flashback template for " + name)
        text = text.replace("\\n", "\n")
    # The commander reduction is evaluated by SA. Keep the full scripted
    # ability, but only the actual mana symbols go into a mana payment.
    special = entry["case"] in {"make_glory", "battle_dominance"}
    mana = price.partition(":")[0] if special else price.removesuffix(" PayLife<3>")
    symbols = "".join("{" + m + "}" for m in mana.split())
    expected = "返照" + symbols if mana == price else "返照～" + symbols + "，支付3点生命。"
    if special:
        expected = ("返照" + symbols + "。此咒语以此法施放时减少{X}来施放，"
                    "X为战场上或统帅区中由你拥有之指挥官间法术力值最大者的数值。")
    if price in ALTERNATIVE:
        expected = "返照～" + ALTERNATIVE[price] + "。"
    if (price not in ALTERNATIVE and not re.fullmatch(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*", mana)
            or not sep or not text or re.search(r"[A-Za-z]{3,}", text)
            or re.split(r"\s*[(（]", suffix, maxsplit=1)[0].strip()
            != expected):
        raise ValueError("Recheck flashback price or rule for " + name)
    label = cost or ALTERNATIVE.get(price)
    if entry["case"] == "copy_kindle":
        label = "请援三个元素"
    key = "AdditionalCost" if cost else "FlashbackCost"
    return dict(kind="Modular", event="flashback_spell", target=entry["case"],
                **({"triggerTexts": {key: label}} if label else {}),
                cost=price, creature=False, trigger=text, keys=[], lines=lines[1:3],
                ops=[["Flashback", int(entry["x"]), int(entry["y"])]])
