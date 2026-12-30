"""Admit event and cost families only with both source and token identities pinned."""
import csv
import hashlib
import re
from pathlib import Path

with Path(__file__).with_suffix(".tsv").open(encoding="utf8") as stream:
    CASES = {r["name"]: r for r in csv.DictReader(stream, delimiter="\t")}

ABILITIES = {"Defender": "守军", "Prowess": "灵技", "Flying": "飞行", "Hexproof": "辟邪", "Infect": "侵染", "Landwalk:Mountain": "山脉行者",
             "Menace": "威慑", "Lifelink": "系命", "Reach": "延势", "Haste": "敏捷", "Trample": "践踏",
             "Deathtouch": "死触", "Decayed": "败朽", "Landwalk:Forest": "树林行者", "Vigilance": "警戒"}


ACTION_TOKENS = {
    "c_a_mutagen": "{1}，{T}，牺牲此衍生物：在目标生物上放置一个+1/+1指示物。只能于法术时机起动。",
    "c_a_map_explore": "{1}，{T}，牺牲此衍生物：令目标由你操控的生物勘察。只能于法术时机起动。",
    "c_a_lander_search": "{2}，{T}，牺牲此衍生物：从你的牌库中搜寻一张基本地牌，将之横置放进战场，然后洗牌。",
    "c_a_blood_draw": "{1}，{T}，弃一张牌，牺牲此衍生物：抓一张牌。",
}


UNIT_RULES = {
    "r_0_2_dragon_egg_defender_dies_dragon": "守军。当此衍生物死去时，派出一个2/2红色龙衍生生物，且具有飞行与「{R}：此衍生物得+1/+0直到回合结束。」",
    "g_1_1_boar_food": "当此衍生物死去时，派出一个食品衍生物。",
    "g_2_2_ooze_dies_two_1_1": "当此衍生物死去时，派出两个1/1绿色流浆衍生生物。",
    "u_3_3_fish_dies_whale": "当此衍生物死去时，派出一个6/6蓝色鲸鱼衍生生物，且具有「当此衍生物死去时，派出一个9/9蓝色巨海兽衍生生物。」",
    "u_6_6_whale_dies_kraken": "当此衍生物死去时，派出一个9/9蓝色巨海兽衍生生物。",
    "u_1_1_fish_unblockable": "此衍生物不能被阻挡。",
    "r_3_1_elemental_spark_elemental": "践踏、敏捷。在结束步骤开始时，牺牲此衍生物。",
    "r_1_1_mercenary_pump_sorcery": "{T}：目标由你操控的生物得+1/+0直到回合结束。只能于法术时机起动。",
    "g_1_1_elf_druid_llanowar_elves": "{T}：加{G}。",
    "w_1_1_kithkin_soldier_goldmeadow_harrier": "{W}，{T}：横置目标生物。",
    "r_2_2_dragon_flying_firebreathing": "飞行。{R}：此生物得+1/+0直到回合结束。",
}


# Secondary templates are independent scripts. Pin them too, including the
# grandchild of Reef Worm. The same creature name can refer to different
# generations, so follow the creator's template instead of looking up by name.
CHILDREN = {
    "r_0_2_dragon_egg_defender_dies_dragon": ("r_2_2_dragon_flying_firebreathing", "e52fcd30232041683584cf2d71d3bb207e497e972ad71b25d80dba8b844c664a", "龙", 8),
    "g_1_1_boar_food": ("c_a_food_sac", "463465d7c64b4c148e6bb0867bd1eddc9a9aba03e4c1ffd0ebb9196fdaad1bc7", "食品", 0),
    "g_2_2_ooze_dies_two_1_1": ("g_1_1_ooze", "f5b0a49df6ff9eafc5e3f4e911493d44adcfd822d9558c28425e6363075f1629", "流浆", 16),
    "u_3_3_fish_dies_whale": ("u_6_6_whale_dies_kraken", "bfec1529b7f29a466d46ead607de8e6bb192a149fa531711f903892b706f01c3", "鲸鱼", 2),
    "u_6_6_whale_dies_kraken": ("u_9_9_kraken", "7a8d8ea405382cc661e1890795f91cd3662f5ded7a454d06ea8b9498f19fb766", "巨海兽", 2),
}


def token_literal(spec, tokens, literal, ancestors=()):
    key, script, label, colors, keywords, rule = spec
    child = "None"
    if key in CHILDREN:
        from catalog import ARTIFACT_TOKENS
        next_key, expected, name, mask = CHILDREN[key]
        if next_key in (*ancestors, key) or re.findall(r"TokenScript\$ (\w+)", script) != [next_key]:
            raise ValueError("Unexpected child for " + key)
        text = tokens[next_key].strip()
        if hashlib.sha256(text.encode()).hexdigest() != expected:
            raise ValueError("Revalidate child " + next_key)
        desc = ARTIFACT_TOKENS["Food"][2] if next_key == "c_a_food_sac" else UNIT_RULES.get(next_key, "")
        nested = token_literal((next_key, text, name, mask, desc, keywords), tokens, literal, (*ancestors, key))
        child = "Some(&" + nested + ")"
    return ("TokenSpec { key: %s, script: %s, zh: %s, colors: %d, keywords: %s, rule: %s, child: %s }"
            % (literal(key), literal(script), literal(label), colors, literal(keywords), literal(rule), child))


def profile(script):
    from modular import localized
    name = script.partition("\n")[0].removeprefix("Name:")
    case = CASES.get(name)
    if not case or hashlib.sha256(script.encode()).hexdigest() != case["card_sha256"]:
        return
    lines = script.splitlines()
    creature = "Creature" in lines[2].split(":")[1].split()
    cost = re.search(r"^A:AB\$ Token \| Cost\$ ([^|\n]+)", script, re.M)
    rule = localized()[name].split(" (")[0]
    if cost:
        rule = rule.split("：", 1)[-1]
    price = cost[1].strip() if cost else ""
    if case["scenario"] == "flashback":
        # SA defaults an omitted TokenAmount to one. Never do this for a
        # present but non-numeric field (for example a graveyard count).
        spell, = [l for l in lines if l.startswith("A:SP$ Token | ")]
        fields = dict(part.split("$ ", 1) for part in spell.split(" | ")[1:])
        if (set(fields) - {"TokenScript", "TokenOwner", "TokenAmount", "TokenTapped", "SpellDescription"}
                or fields.get("TokenOwner") != "You" or fields.get("TokenScript") != case["key"]
                or fields.get("TokenAmount", "1") != case["amount"]
                or fields.get("TokenTapped", "True") != "True"):
            raise ValueError("Recheck flashback token effect for " + name)
        # Keep the instructions on the stack separate from the graveyard cost.
        price, = [l.removeprefix("K:Flashback:") for l in lines if l.startswith("K:Flashback:")]
        if not re.fullmatch(r"(?:\d+|[WUBRG])(?: [WUBRG])*", price):
            raise ValueError("Unsupported flashback payment for " + name)
        rule, sep, rest = localized()[name].partition("\\n")
        rule = rule.split(" (")[0]
        printed = re.split(r"\s*[(（]", rest, maxsplit=1)[0].strip()
        if not sep or printed != "返照" + "".join("{" + m + "}" for m in price.split()):
            raise ValueError("Recheck flashback cost for " + name)
    if case["scenario"] == "child_egg":
        rule = rule.split("\\n", 1)[-1]
    if case["scenario"] == "limit_odds":
        rule = rule.replace("\\n", "\n")
    if case["scenario"] in {"limit_keeper", "unit_elves", "unit_harrier"}:
        price = localized()[name].split("：", 1)[0]
    if case["scenario"].startswith(("payment_", "spend_")):
        # Use the printed cost in the existing card picker. SA parses the
        # machine-readable cost directly from the original ability script.
        if cost:
            price, sep, rule = localized()[name].split(" (")[0].partition("：")
        else:
            price, sep, rule = localized()[name].replace("\\n", "\n").partition("\n")
        assert price and sep and not re.search("[a-zA-Z]{3,}", price), (name, price)
    assert "派出" in rule and not re.search("[a-zA-Z]{3,}", rule), (name, rule)
    return dict(kind="Modular", event="token_event", target=case["scenario"],
                cost=price, creature=creature,
                ops=[["Token", int(case["amount"]), int("TokenTapped$ True" in script)]],
                trigger=rule, keys=[], lines=lines[1:4 if creature else 3])


def opponent_creature_minimum(script):
    # SA evaluates Valid with a different player context for each member
    # of PlayerCountOpponents. Without YouCtrl it counts the whole table.
    line = "SVar:Y:PlayerCountOpponents$LowestValid Creature\n"
    if script.splitlines(keepends=True).count(line) != 1:
        raise ValueError("Recheck opponent creature count")
    return script.replace(line, line[:-1] + ".YouCtrl\n")


def reserve_tap_source(script):
    # SA builds the extra tap pool before spending {T}. Reserve that source
    # for the symbol, including when the source matches the additional type.
    revised, count = re.subn(r"( T tapXType<[12]/(?:Creature|Ally))>", r"\1.Other>", script)
    if count != 1:
        raise ValueError("Recheck combined tap cost")
    return revised


def grouped_expiry(script, target):
    # SA b49fb2d creates a separate AtEOT trigger per object. These spells
    # create one delayed ability for the whole set, including if one leaves.
    exile = target in ("quantity_exile", "make_cats")
    action = "Exile" if exile else "Sacrifice"
    marker = " | AtEOT$ " + action
    if script.count(marker) != 1 or script.count("Oracle:") != 1:
        raise ValueError("Recheck delayed token expiry")
    effect = ("ChangeZone | Defined$ DelayTriggerRemembered | Origin$ Battlefield | Destination$ Exile"
              if exile else "SacrificeAll | Defined$ DelayTriggerRemembered | Controller$ You")
    return script.replace(marker, " | RememberTokens$ True | SubAbility$ DBDelay").replace(
        "Oracle:", "SVar:DBDelay:DB$ DelayedTrigger | Mode$ Phase | Phase$ End of Turn | "
        "RememberObjects$ Remembered | Execute$ DBExpire | SubAbility$ DBCleanup\n"
        f"SVar:DBExpire:DB$ {effect}\nSVar:DBCleanup:DB$ Cleanup | ClearRemembered$ True\nOracle:")



def preview_template(script, tokens):
    """Find an existing, identical token definition for isolated trial workers.

    Returns a registration template only. Parent cost, trigger, ownership and
    amount must still be validated on the parent script before admission.
    """
    refs = set(re.findall(r"TokenScript\$ ([^|\n]+)", script))
    if len(refs) != 1:
        return None
    key = next(iter(refs)).strip()
    if key not in tokens:
        return None
    digest = hashlib.sha256(tokens[key].strip().encode()).hexdigest()
    candidates = [row for row in CASES.values()
                  if row["key"] == key and row["token_sha256"] == digest]
    # Ignore the display separator only. Never guess between distinct labels.
    if len({row["label"].replace("／", "") for row in candidates}) != 1:
        return None
    return min(candidates, key=lambda r: (len(r["label"]), r["name"]))["name"]


def generator(name, tokens, check):
    case = CASES[name]
    key = case["key"]
    token = tokens[key].strip()
    if hashlib.sha256(token.encode()).hexdigest() != case["token_sha256"]:
        raise ValueError("Revalidate token " + key)
    if key == "c_1_1_a_borg":
        return key, token, case["label"], 0, "", check["trigger"]
    if key in {"c_land_forest", "g_3_3_forest_tentacle"}:
        return key, token, case["label"], 16 if key.startswith("g_") else 0, "{T}：加{G}。", check["trigger"]
    if key == "new_planet":
        return key, token, case["label"], 0, "{T}：加一点任意颜色的法术力。", check["trigger"]
    if key == "cadet":
        return key, token, case["label"], 0, "", check["trigger"]
    if key == "g_1_1_forest_dryad_land":
        return key, token, case["label"], 16, "{T}：加{G}。", check["trigger"]
    lines = token.splitlines()
    colors = {"white": 1, "blue": 2, "black": 4, "red": 8, "green": 16, "colorless": 0}
    mask = sum(colors[x] for x in next(l[7:] for l in lines if l.startswith("Colors:")).split(","))
    keywords = "、".join(ABILITIES[l[2:]] for l in lines if l.startswith("K:"))
    if key in UNIT_RULES:
        keywords = UNIT_RULES[key]
    elif key in ACTION_TOKENS:
        keywords = ACTION_TOKENS[key]
    elif key == "c_a_powerstone_mana":
        keywords = "{T}：加{C}。此法术力不能用来施放非神器咒语。"
    elif key in {"c_a_treasure_sac", "c_a_food_sac"}:
        from catalog import ARTIFACT_TOKENS
        keywords = ARTIFACT_TOKENS[lines[0].split(":")[1].split()[0]][2]
    elif key == "bg_1_1_pest_dies_gain_life":
        keywords = "当此衍生物死去时，你获得1点生命。"
    elif key in {"r_1_1_devil_dies_ping", "r_1_1_devil_dies_dmg"}:
        keywords = "当此衍生物死去时，它对任意一个目标造成1点伤害。"
    elif key == "b_0_1_wizard_noncreature_ping":
        keywords = "每当你施放非生物咒语时，此衍生物对每位对手各造成1点伤害。"
    elif key == "g_2_2_bird_landfall_pump":
        keywords = "每当一个地在你的操控下进场时，此衍生物得+1/+0直到回合结束。"
    elif key == "g_1_1_wolf_sound_the_call":
        keywords = "所有坟墓场中每有一张名称为扬起召令的牌，此衍生物便得+1/+1。"
    elif key == "c_1_1_a_drone_flying_flyblocker":
        keywords = "飞行。此衍生物只能阻挡具飞行异能的生物。"
    elif key == "c_0_0_a_construct_artifact_count":
        keywords = "你每操控一个神器，此衍生物便得+1/+1。"
    elif key == "b_1_1_fungus_noblock":
        # SA parses the self-only restriction as a keyword on token definitions.
        # The original template was fingerprinted above. Preserve the Oracle line.
        restriction = "S:Mode$ CantBlock | ValidCard$ Creature.Self | Description$ This token can't block."
        if token.splitlines().count(restriction) != 1:
            raise ValueError("Unexpected blocking condition for " + key)
        token = token.replace(restriction, "K:CARDNAME can't block.")
        keywords = "此衍生物不能进行阻挡。"
    elif key in {"c_0_1_eldrazi_spawn_sac", "c_1_1_eldrazi_scion"}:
        keywords = "牺牲此衍生物：加{C}。"
    return key, token, case["label"], mask, keywords, check["trigger"]
