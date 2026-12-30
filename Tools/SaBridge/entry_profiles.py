"""Pinned entry-trigger cohort. Generated objects never grant deck eligibility."""
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
CASE = "wire::entry_tests::entry_resolution"
TRIGGER = "wire::entry_tests::trigger_resolution"
TRIGGER_HASH = "2ca2b80b8840ad12dfb9cb140caea8adcf90caf976425466f5f85775cba55de8"
HASH = "98ca99c31fc9c83df82b767e545ccf4cbbe44f4b54b1dfc84fb189e8dc885236"


def digest(s):
    return hashlib.sha256(s.encode()).hexdigest()


@lru_cache(None)
def cases():
    raw = (HERE / "entry_cases.jsonl").read_text(encoding="utf8")
    rows = list(map(json.loads, raw.splitlines()))
    entries = {c["name"]: c for c in rows if not c.get("miss")}
    if digest(raw) != HASH or len(entries) != 500 or len(rows) != 503:
        raise ValueError("Revalidate entry fixtures")
    return entries


@lru_cache(None)
def triggers():
    raw = (HERE / "trigger_cases.jsonl").read_text(encoding="utf8")
    entries = {r["name"]: r for r in map(json.loads, raw.splitlines())}
    if digest(raw) != TRIGGER_HASH or len(entries) != len(raw.splitlines()) or entries.keys() & cases().keys():
        raise ValueError("Revalidate trigger fixtures")
    return entries


@lru_cache(None)
def templates():
    return json.loads((HERE / "entry_tokens.json").read_text(encoding="utf8"))


def profile(script):
    from modular import localized
    import mosaic_profiles, eclipse_profiles, alchemy_profiles, merge_profiles, aligned_profiles
    name = mosaic_profiles.identity(script)
    import table_profiles
    if name in table_profiles.cases():
        return table_profiles.profile(name, script, localized())
    if name in aligned_profiles.cases():
        row = aligned_profiles.cases()[name]
        live = aligned_profiles.runtime(name, script)
        text, labels = aligned_profiles.rules(row, localized())
        tags = next(line[6:].split() for line in live.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry", target="trigger202", trigger=text,
                    triggerTexts=labels, creature="Creature" in tags, fixture=row["seq"],
                    lane=row["lane"], templates=templates()["sources"].get(name, []),
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", live, re.M)],
                    requires=[aligned_profiles.CASE])
    if name in merge_profiles.cases():
        row = merge_profiles.cases()[name]
        live = merge_profiles.runtime(name, script)
        text, labels = merge_profiles.rules(row, localized())
        tags = next(line[6:].split() for line in live.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry", target="trigger202", trigger=text,
                    triggerTexts=labels, creature="Creature" in tags, fixture=row["seq"],
                    lane=row["lane"], templates=templates()["sources"].get(name, []),
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", live, re.M)],
                    requires=[merge_profiles.CASE])
    if name in alchemy_profiles.cases():
        row = alchemy_profiles.cases()[name]
        live = alchemy_profiles.runtime(name, script)
        text, labels = alchemy_profiles.rules(row, localized())
        tags = next(line[6:].split() for line in live.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry", target="trigger202", trigger=text,
                    triggerTexts=labels, creature="Creature" in tags, fixture=row["seq"],
                    lane=row["lane"], templates=templates()["sources"].get(name, []),
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", live, re.M)],
                    requires=[alchemy_profiles.CASE])
    if name in eclipse_profiles.cases():
        row = eclipse_profiles.cases()[name]
        live = eclipse_profiles.runtime(name, script)
        text, labels = eclipse_profiles.rules(row, localized())
        tags = next(line[6:].split() for line in live.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry", target="trigger202", trigger=text,
                    triggerTexts=labels, creature="Creature" in tags, fixture=row["seq"],
                    lane=row["lane"], templates=templates()["sources"].get(name, []),
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", live, re.M)],
                    requires=[eclipse_profiles.CASE])
    if name in mosaic_profiles.cases():
        row = mosaic_profiles.cases()[name]
        live = mosaic_profiles.runtime(name, script)
        text, labels = mosaic_profiles.rules(row, localized())
        tags = next(line[6:].split() for line in live.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry", target="trigger202", trigger=text,
                    triggerTexts=labels, creature="Creature" in tags, fixture=row["seq"],
                    lane=row["lane"], templates=templates()["sources"].get(name, []),
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", live, re.M)],
                    requires=[mosaic_profiles.CASE])
    import wave_profiles
    import burst_profiles, surge_profiles, stride_profiles, leap_profiles
    import cost_profiles, crest_profiles, tide_profiles, brook_profiles, river_profiles, delta_profiles, nova_profiles, pulse_profiles, orbit_profiles, solar_profiles, lunar_profiles, supplement_profiles, dawn_profiles, aurora_profiles, zenith_profiles, horizon_profiles, summit_profiles, alpine_profiles, ridge_profiles, vale_profiles, field_profiles, mesa_profiles, peak_profiles, spire_profiles, atlas_profiles, terra_profiles
    case = terra_profiles.cases().get(name) or atlas_profiles.cases().get(name) or spire_profiles.cases().get(name) or peak_profiles.cases().get(name) or mesa_profiles.cases().get(name) or field_profiles.cases().get(name) or vale_profiles.cases().get(name) or ridge_profiles.cases().get(name) or alpine_profiles.cases().get(name) or summit_profiles.cases().get(name) or horizon_profiles.cases().get(name) or zenith_profiles.cases().get(name) or aurora_profiles.cases().get(name) or dawn_profiles.cases().get(name) or supplement_profiles.cases().get(name) or lunar_profiles.cases().get(name) or solar_profiles.cases().get(name) or orbit_profiles.cases().get(name) or pulse_profiles.cases().get(name) or nova_profiles.cases().get(name) or delta_profiles.cases().get(name) or river_profiles.cases().get(name) or brook_profiles.cases().get(name) or tide_profiles.cases().get(name) or crest_profiles.cases().get(name) or cost_profiles.cases().get(name) or leap_profiles.cases().get(name) or stride_profiles.cases().get(name) or surge_profiles.cases().get(name) or cases().get(name) or triggers().get(name) or wave_profiles.cases().get(name) or burst_profiles.cases().get(name) or burst_profiles.recovered().get(name)
    if not case:
        return None
    if digest(script) != case["script_sha256"]:
        raise ValueError("Changed entry script "+name)
    text = (atlas_profiles.rules(name, localized()) if name in atlas_profiles.cases() else localized()[name]).replace("\\n", "\n").strip()
    if not re.search("[一-龥]", text):
        raise ValueError("Missing entry translation "+name)
    if name in cost_profiles.cases():
        return dict(kind="Entry", event="play_entry", target="cost192", trigger=text,
                    creature="Creature" in next(s for s in script.splitlines() if s.startswith("Types:")).split(":")[1].split(),
                    fixture=case["seq"], lane=case["lane"], ops=[], templates=[], requires=[cost_profiles.CASE])
    if name in terra_profiles.cases() or name in atlas_profiles.cases() or name in spire_profiles.cases() or name in peak_profiles.cases() or name in mesa_profiles.cases() or name in field_profiles.cases() or name in vale_profiles.cases() or name in ridge_profiles.cases() or name in alpine_profiles.cases() or name in summit_profiles.cases() or name in horizon_profiles.cases() or name in zenith_profiles.cases() or name in aurora_profiles.cases() or name in dawn_profiles.cases() or name in supplement_profiles.cases() or name in lunar_profiles.cases() or name in solar_profiles.cases() or name in orbit_profiles.cases() or name in pulse_profiles.cases() or name in nova_profiles.cases() or name in delta_profiles.cases() or name in river_profiles.cases() or name in brook_profiles.cases() or name in tide_profiles.cases() or name in crest_profiles.cases() or name in leap_profiles.cases() or name in stride_profiles.cases() or name in surge_profiles.cases() or name in wave_profiles.cases() or name in burst_profiles.cases() or name in burst_profiles.recovered():
        required = (terra_profiles.CASE if name in terra_profiles.cases() else atlas_profiles.CASE if name in atlas_profiles.cases() else spire_profiles.CASE if name in spire_profiles.cases() else peak_profiles.CASE if name in peak_profiles.cases() else mesa_profiles.CASE if name in mesa_profiles.cases() else field_profiles.CASE if name in field_profiles.cases() else vale_profiles.CASE if name in vale_profiles.cases() else ridge_profiles.CASE if name in ridge_profiles.cases() else alpine_profiles.CASE if name in alpine_profiles.cases() else summit_profiles.CASE if name in summit_profiles.cases() else horizon_profiles.CASE if name in horizon_profiles.cases() else zenith_profiles.CASE if name in zenith_profiles.cases() else aurora_profiles.CASE if name in aurora_profiles.cases() else dawn_profiles.CASE if name in dawn_profiles.cases() else supplement_profiles.CASE if name in supplement_profiles.cases() else lunar_profiles.CASE if name in lunar_profiles.cases() else solar_profiles.CASE if name in solar_profiles.cases() else orbit_profiles.CASE if name in orbit_profiles.cases() else pulse_profiles.CASE if name in pulse_profiles.cases() else nova_profiles.CASE if name in nova_profiles.cases() else delta_profiles.CASE if name in delta_profiles.cases() else river_profiles.CASE if name in river_profiles.cases() else brook_profiles.CASE if name in brook_profiles.cases() else tide_profiles.CASE if name in tide_profiles.cases() else
                    crest_profiles.CASE if name in crest_profiles.cases() else
                    leap_profiles.CASE if name in leap_profiles.cases() else
                    stride_profiles.CASE if name in stride_profiles.cases() else
                    surge_profiles.CASE if name in surge_profiles.cases() else
                    burst_profiles.RECOVERY_CASE if name in burst_profiles.recovered() else
                    burst_profiles.CASE if name in burst_profiles.cases() else wave_profiles.CASE)
        tags = next(line[6:].split() for line in script.splitlines() if line.startswith("Types:"))
        return dict(kind="Entry", event="play_entry",
                    target="Specialize" if name in ("Gut, Fanatical Priestess","Klement, Novice Acolyte","Alora, Rogue Companion","Lae'zel, Githyanki Warrior","Wyll, Pact-Bound Duelist") else case["lane"]+"202" if required in (lunar_profiles.CASE,supplement_profiles.CASE,dawn_profiles.CASE,aurora_profiles.CASE,zenith_profiles.CASE,horizon_profiles.CASE,summit_profiles.CASE,alpine_profiles.CASE,ridge_profiles.CASE,vale_profiles.CASE,field_profiles.CASE,mesa_profiles.CASE,peak_profiles.CASE,spire_profiles.CASE,atlas_profiles.CASE,terra_profiles.CASE) else case["lane"]+"201" if required == solar_profiles.CASE else case["lane"]+"200" if required == orbit_profiles.CASE else case["lane"]+"199" if required == pulse_profiles.CASE else case["lane"]+"198" if required == nova_profiles.CASE else ("spell" if case["lane"] == "response" else case["lane"])+"197" if required == delta_profiles.CASE else case["lane"]+"196" if required == river_profiles.CASE else case["lane"]+"195" if required == brook_profiles.CASE else case["lane"]+"194" if required == tide_profiles.CASE else case["lane"]+"193" if required == crest_profiles.CASE else case["lane"]+"191" if required == leap_profiles.CASE else case["lane"]+"190" if required == stride_profiles.CASE else case["lane"]+"189" if required == surge_profiles.CASE else "entry", trigger=text,
                    **({"cost":"5"} if name == "Gut, Fanatical Priestess" else {"cost":"2"} if name in ("Klement, Novice Acolyte", "Alora, Rogue Companion","Wyll, Pact-Bound Duelist") else {"cost":"1"} if name=="Lae'zel, Githyanki Warrior" else {}),
                    creature="Creature" in tags, fixture=case["seq"], lane=case["lane"],
                    ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", script, re.M)],
                    templates=templates()["sources"].get(name, []), requires=[required])
    return dict(kind="Entry", event="play_entry", target="entry", trigger=text,
                ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", script, re.M)],
                templates=templates()["sources"].get(name, []), fixture=case["seq"],
                requires=[TRIGGER if name in triggers() else CASE])


RULES = {
    "b_1_1_rat_lord": "你每操控一个其他老鼠，此衍生物便得+1/+1。",
    "b_1_1_snake_deathtouch": "死触",
    "b_1_1_vampire_knight_lifelink": "系命",
    "b_7_7_demon_lord_of_the_pit": "飞行，践踏。在你的维持开始时，牺牲另一个生物。若你无法如此作，此衍生物对你造成7点伤害。",
    "c_1_1_spirit_cant_block": "此衍生物不能阻挡非精怪生物，也不能被其阻挡。",
    "c_2_2_a_insect_flying_wirefly": "飞行",
    "c_5_5_a_djinn_flying": "飞行",
    "c_a_black_lotus": "{T}，牺牲黑莲花：加三点任意单色的法术力。",
    "c_a_equipment_bling": "佩带此武具的生物得+1/+0。佩带{1}",
    "c_a_equipment_stoneforged_blade": "不灭。佩带此武具的生物得+5/+5且具有连击异能。佩带{0}",
    "c_a_etherium_cell_mana": "{T}，牺牲此衍生物：加一点任意颜色的法术力。",
    "c_a_meteorite": "当此衍生物进战场时，它对任意一个目标造成2点伤害。{T}：加一点任意颜色的法术力。",
    "c_e_shard_scry_draw": "{2}，牺牲此衍生物：占卜1，然后抓一张牌。",
    "cherubael": "飞行",
    "g_1_1_elf_druid_mana": "{T}：加{G}。",
    "g_2_1_spider_reach": "延势",
    "g_2_2_spider_reach": "延势",
    "g_x_x_ooze_gutter_grime": "此衍生物的力量和防御力各等同于来源结界上的黏液指示物数量。",
    "gw_1_1_alien_insect_flying": "飞行",
    "gw_5_5_wolf_voja_fenstalker": "践踏",
    "neuroflux_heirloom": "佩带此武具的生物得+1/+1。佩带{2}",
    "r_1_1_phyrexian_goblin_haste": "敏捷",
    "r_1_1_wizard_planeswalker_mana": "{T}：加{R}。此法术力只能用来施放鹏洛客咒语。",
    "r_2_1_elemental_trample_haste": "践踏，敏捷",
    "r_4_4_scorpion_dragon_flying_haste": "飞行，敏捷",
    "u_2_2_elemental_flying": "飞行",
    "u_3_3_angel_flying": "飞行",
    "u_6_5_leviathan_hexproof": "辟邪",
    "ub_1_1_faerie_rogue_flying": "飞行",
    "ur_1_1_otter_prowess": "灵技",
    "vecna": "不灭。在你的结束步骤开始时，若你本回合中失去了2点或更多生命，派出一个2/2黑色灵俑衍生生物。当维克那进战场时，你抓一张牌且失去2点生命。在你的维持开始时，你可以支付{2}。若你如此作，你抓一张牌且失去2点生命。在你回合的战斗开始时，维克那得+X/+X直到回合结束，X为你的手牌数量。",
    "w_2_2_soldier_vigilance": "警戒",
    "w_4_4_avatar_flying": "飞行",
    "w_4_4_bird_soldier_flying": "飞行",
    "w_x_x_avatar_life_total": "此衍生物的力量和防御力各等同于你的总生命。",
    "wb_1_1_vampire_lifelink": "系命",
    "wb_x_x_spirit_enchantment_experience": "此生物的力量和防御力各等同于你具有的经验指示物数量。",
    "wubrg_10_10_a_construct_mechtitan": "飞行，警戒，践踏，系命，敏捷",
    # End peak rules
    "b_1_1_insect_flying": "飞行",
    "b_1_1_skeleton_regen": "{B}：重生此衍生物。",
    "b_2_2_astartes_warrior_menace": "威慑",
    "b_2_2_bird_flying": "飞行",
    "b_2_2_zombie_haste_tombspawn": "敏捷",
    "b_5_5_demon_spirit_urami_flying": "飞行",
    "b_5_5_horror_villain_the_void": "飞行，不灭。虚无每次战斗若能攻击，则必须攻击。",
    "bg_1_1_pest_diegain": "当此衍生物死去时，你获得1点生命。",
    "bg_1_1_snake_enchantment_deathtouch": "死触",
    "bg_2_1_spider_menace_reach": "威慑，延势",
    "c_0_0_a_thopter_flying": "飞行",
    "c_0_2_a_wall_defender": "守军",
    "c_1_1_eldrazi_sliver_mana": "牺牲此生物：加{C}。",
    "c_4_4_a_robot_noblock": "此衍生物不能进行阻挡。",
    "c_4_4_eldrazi_angel_flying_vigilance": "飞行，警戒",
    "c_a_rock_equipment": "佩带此武具的生物具有「{1}，{T}，牺牲石块：此生物对任意一个目标造成2点伤害。」佩带{1}",
    "c_x_x_a_sculpture": "此衍生物的力量和防御力各等同于由你操控的雕塑数量。",
    "g_1_1_snake_deathtouch": "死触",
    "g_3_3_phyrexian_beast_toxic_1": "下毒1",
    "guenhwyvar": "践踏",
    "incubator_c_0_0_a_phyrexian": "{2}：转化此衍生物。",
    "marit_lage": "飞行，不灭",
    "murf": "不灭",
    "r_3_1_elemental_shaman_haste": "敏捷",
    "r_4_4_dinosaur_dragon_flying": "飞行",
    "r_aura_mark_of_the_rani_goad": "结附于生物。所结附的生物得+2/+2且受煽惑。",
    "r_x_1_elemental_trample_haste": "践踏，敏捷",
    "settlement": "结附于地。所结附的地具有「{T}：加一点任意颜色的法术力。」",
    "tarmogoyf": "塔莫耶夫的力量等同于所有坟墓场中的牌共有多少种牌张类别，其防御力等同于该数量加1。",
    "u_5_5_dragon_spirit_flying": "飞行",
    "u_empower": "−1：刺探1。\n−3：抓一张牌。",
    "u_x_x_orb_flying": "飞行",
    "virtuous_role": "结附于生物。你每操控一个结界，所结附的生物便得+1/+1。",
    "w_4_4_elemental_flying": "飞行",
    "w_5_5_angel_baneslayer": "飞行，先攻，系命，反恶魔保护，反龙保护",
    # End mesa rules
    "b_3_3_a_dalek_menace": "威慑",
    "b_4_4_zombie_warrior_vigilance": "警戒",
    "c_0_3_wall_defender_reach": "守军、延势",
    "c_1_1_a_pentavite_flying": "飞行",
    "c_5_5_a_vehicle_zeppelin_flying": "飞行，搭载3",
    "c_a_book_equipment_wasteland_survival_guide": "由你操控的永久物上每有一个任务指示物，佩带此武具的生物便得+1/+1。佩带{1}",
    "c_a_icy_manalith": "{T}：加一点任意颜色的法术力。",
    "g_0_0_ooze_trample": "践踏",
    "g_0_1_wall_defender_wood": "守军",
    "g_1_1_insect_flying_butterfly": "飞行",
    "g_2_2_cat_legendary_zabu": "地落～每当由你操控的地进战场时，在扎布上放置一个+1/+1指示物。",
    "g_3_4_treefolk_reach": "延势",
    "g_5_5_beast_trample": "践踏",
    "g_x_x_lhurgoyf_tarmogoyf": "塔莫耶夫的力量等同于所有坟墓场中牌的类别数量，防御力等同于该数量加一。",
    "r_1_1_elemental_haste": "敏捷",
    "r_1_1_soldier_haste": "敏捷",
    "r_4_2_pirate_noblock": "此衍生物不能进行阻挡。",
    "r_4_4_hellion_haste": "敏捷",
    "r_x_1_phyrexian_horror_trample_haste": "践踏、敏捷",
    "u_2_2_shapeshifter_changeling": "化形",
    "ug_2_2_drake_flying": "飞行",
    "w_3_3_bird_flying_gwaihir": "飞行。每当此衍生物攻击时，目标进行攻击的生物获得飞行异能直到回合结束。",
    "wu_1_1_cat_bird_flying": "飞行",
    # End field rules
    # End vale rules
    "c_1_1_spirit_spirit_only": "此衍生物不能阻挡非精怪生物，也不能被非精怪生物阻挡。",
    "u_4_4_sphinx_flying": "飞行",
    # End ridge rules
    "b_1_1_insect_warrior_flying": "飞行",
    "bg_1_1_pest_lifegain": "当此衍生物死去时，你获得1点生命。",
    "c_a_banana_rg_life": "{T}，牺牲此衍生物：加{R}或{G}。你获得2点生命。",
    "lotus": "{T}，牺牲此神器：加三点任意一种颜色的法术力。",
    "rg_a_heartwood": "{T}：加{R}或{G}。",
    # End alpine rules
    "c_1_1_pilot_crew": "此衍生物搭载载具时视同其力量比实际大2。",
    "c_x_x_a_golem_haste": "敏捷",
    "g_1_1_human_monk_mana": "{T}：加{G}。",
    "w_4_4_angel_warrior_flying_vigilance": "飞行，警戒",
    # End summit rules
    "b_1_1_assassin_deathtouch_haste": "死触，敏捷",
    "b_1_1_bird_flying_noblock": "飞行。此衍生物不能进行阻挡。",
    "b_1_1_fungus_noblock": "此衍生物不能进行阻挡。",
    "b_1_1_vampire_rogue_lifelink": "系命",
    "c_1_1_spirit_lifelink_haste": "系命，敏捷",
    "c_4_4_a_construct_flying_haste": "飞行，敏捷",
    "c_a_equipment_sturdy_shield": "佩带此武具的生物得+1/+2。佩带{2}",
    "g_0_0_ooze_cda_graveyard_types": "此衍生物的力量等同于你坟墓场中牌的牌张类别数量，其防御力等同于该数量加1。",
    "g_4_4_troll_warrior_trample": "践踏",
    "gw_8_8_elemental_vigilance": "警戒",
    "r_5_5_dragon_spirit_flying": "飞行",
    "u_0_2_illusion_block_no_untap": "每当此衍生物阻挡一个生物时，该生物于其操控者的下一个重置步骤中不能重置。",
    "ur_1_1_insect_flying_haste": "飞行，敏捷",
    "w_1_3_wall_defender": "守军",
    "w_2_1_insect_flying": "飞行",
    "w_3_4_bird_flying": "飞行",
    "w_4_4_beast_cant_attack_or_block_alone": "此衍生物不能单独攻击或阻挡。",
    "w_6_6_angel_akroma_wrath": "飞行，先攻，警戒，践踏，敏捷，反黑保护与反红保护",
    "w_x_x_spirit_cleric_spirits": "此衍生物的力量和防御力各等同于由你操控的精怪数量。",
    "wubrg_4_4_dragon_reliquary_dragon_flying_lifelink": "飞行，系命。当此衍生物进场时，它对任意一个目标造成3点伤害。",
    # End horizon rules
    "b_1_1_assassin_deathtouch_pw": "死触。每当此衍生物对鹏洛客造成伤害时，消灭该鹏洛客。",
    "b_1_1_zombie_goblin_festering_goblin": "当此衍生物死去时，目标生物得-1/-1直到回合结束。",
    "b_1_2_bat_flying_nosferatu": "飞行。{1}{B}，牺牲此衍生物：将一张牌名为辛格氏吸血妖的放逐牌在其拥有者操控下移回战场。",
    "b_2_2_pirate_menace": "威慑",
    "bg_1_1_insect_flying": "飞行",
    "boo": "践踏，敏捷",
    "c_1_1_a_construct_defender": "守军",
    "c_1_1_a_insect_flying_haste_hornet": "飞行，敏捷",
    "c_1_1_a_triskelavite_flying": "飞行。牺牲此衍生物：它对任意一个目标造成1点伤害。",
    "cragflame": "佩带此武具的生物得+1/+1且具有警戒、践踏与敏捷异能。佩带{2}",
    "g_0_1_egg_defender": "守军",
    "g_1_1_minion_moloid": "每当此衍生物攻击时，你可以磨一张牌。",
    "g_4_4_cat_god_tiger_god": "虎神不能被多于一个生物阻挡。",
    "g_6_1_insect_shroud": "帷幕",
    "r_1_1_devil_dies_ping": "当此衍生物死去时，它对任意一个目标造成1点伤害。",
    "r_1_1_mercenary_pump": "{T}：目标由你操控的生物得+1/+0直到回合结束。只能于法术时机起动。",
    "r_2_1_goblin_haste": "敏捷",
    "r_5_1_elemental_lightning_rager": "践踏，敏捷。在结束步骤开始时，牺牲此衍生物。",
    "rw_2_2_human_knight_trample_haste": "践踏，敏捷",
    "u_0_1_plant_wall_defender_kelp": "守军",
    "u_1_1_bird_flying_vigilance": "飞行，警戒",
    "u_1_1_faerie_cloud_sprite": "飞行。此衍生物只能阻挡具飞行异能的生物。",
    "u_1_1_illusion_plus_per_other_illusion": "你每操控一个其他虚影，此衍生物便得+1/+0。",
    "u_2_2_drake_flying": "飞行",
    "w_0_3_wall_defender": "守军",
    "w_2_2_pegasus_flying": "飞行",
    "w_2_2_spirit_flying": "飞行",
    "wb_4_3_vampire_demon_flying": "飞行",
    # End zenith rules
    "b_5_5_demon_flying": "飞行",
    "rw_1_1_soldier_haste": "敏捷",
    "u_1_1_squid_landwalk_island": "海岛行者",
    "r_3_1_elemental_haste": "敏捷",
    "r_x_x_dragon_illusion_flying_haste": "飞行，敏捷",
    "w_aura_contract": "结附于生物。每当所结附的生物攻击时，若它正攻击你的某位对手，则它得+2/+0直到回合结束。否则，其操控者失去2点生命。",
    "w_3_3_angel_flying": "飞行",
    "c_1_1_a_robot_hero_flying": "飞行",
    "stone_boulder": "守军",
    "c_1_1_a_sculpture_treasure": "{T}，牺牲此衍生物：加一点任意颜色的法术力。",

    "r_aura_smoke_blessing": "结附于生物。当所结附的生物死去时，它对其操控者造成1点伤害，且你派出一个珍宝衍生物。",
    "u_1_1_merfolk_hexproof": "辟邪",
    "r_7_1_elemental_trample_haste": "践踏，敏捷",
    "b_x_x_demon_flying": "飞行",
    "wu_1_1_bird_flying": "飞行",
    "g_1_1_insect_flying_deathtouch": "飞行，死触",
    "u_1_1_a_thopter_flying": "飞行",
    "r_2_2_imp_dies_dmg_opp": "当此衍生物死去时，它对每位对手各造成2点伤害。",
    "g_3_3_tyranid_warrior_trample": "践踏",
    "u_1_1_fish_unblockable": "此衍生物不能被阻挡。",
    "w_1_1_tribble_noblock": "此衍生物不能进行阻挡。",
    "g_4_2_plant_warrior_reach": "延势",
    "c_1_1_pilot_tappower": "此衍生物搭载载具和乘驾坐骑时视同其力量多2。",
    "r_4_4_dragon_flying_karox": "飞行",
    "wu_2_2_knight_vigilance": "警戒",
    "r_1_1_goblin_attack_each_combat": "此衍生物每次战斗若能攻击，则必须攻击。",
    "r_1_1_pirate_noblock_mustattack": "此衍生物不能进行阻挡。此衍生物每次战斗若能攻击，则必须攻击。",
    "b_0_1_wizard_ping": "每当你施放非生物咒语时，此衍生物对每位对手各造成1点伤害。",
    "b_2_2_zombie_knight_menace": "威慑",
    "b_3_3_angel_flying": "飞行",
    "brg_3_3_cat_dragon_flying": "飞行",
    "c_3_4_a_gargoyle_flying": "飞行",
    "c_a_junk_play": "{T}，牺牲此衍生物：放逐你的牌库顶牌。本回合中，你可以使用该牌。只能于法术时机起动。",
    "c_a_munitions": "当此衍生物离开战场时，它对任意一个目标造成2点伤害。",
    "g_x_x_dinosaur_beast_trample": "践踏",
    "gw_2_2_elf_knight_vigilance": "警戒",
    "land_mine": "{R}，牺牲此衍生物：此衍生物对目标不具飞行异能的攻击生物造成2点伤害。",
    "r_2_2_spirit_menace": "威慑",
    "r_3_1_elemental_trample_haste": "践踏，敏捷",
    "r_4_4_dragon_flying": "飞行",
    "r_6_6_dragon_flying": "飞行",
    "rg_4_4_giant_warrior_haste": "敏捷",
    "sorcerer_role": "结附于生物。所结附的生物得+1/+1且具有「每当此生物攻击时，占卜1。」",
    "u_1_1_bird_flying_flyblocker": "飞行。此衍生物只能阻挡具飞行异能的生物。",
    "u_1_1_illusion_flying": "飞行",
    "u_1_1_jellyfish_flying": "飞行",
    "u_1_1_tyranid_gargoyle_flying": "飞行",
    "u_3_3_weird_defender_flying": "守军，飞行",
    "ub_1_1_horror_flying": "飞行",
    "ur_3_3_elemental_flying": "飞行",
    "w_2_2_astartes_warrior_vigilance": "警戒",
    "w_2_2_human_knight_artifact_entered_pump": "只要本回合中有神器在你的操控下进场，此衍生物便得+2/+2。",
    "w_young_hero_role": "结附于生物。所结附的生物具有「每当此生物攻击时，若其防御力等于或小于3，则在其上放置一个+1/+1指示物。」",
    "u_1_1_faerie_dragon_flying": "飞行",
    "w_2_2_samurai_vigilance": "警戒",
    "g_1_1_wolf_wolves_of_the_hunt": "与其他名称为狩猎狼群的生物结合。",

    "new_planet": "{T}：加一点任意颜色的法术力。",
    "rg_2_2_worm_noblock": "此衍生物不能进行阻挡。",
    "g_1_1_phyrexian_insect_infect": "侵染",
    "c_1_1_a_drone_flying_flyblocker": "飞行。此衍生物只能阻挡具飞行异能的生物。",
    "r_3_3_ape_villain_haste": "敏捷",
    "bg_1_1_pest_dies_gain_life": "当此衍生物死去时，你获得1点生命。",

    "wb_2_1_inkling_flying": "飞行", "c_1_1_eldrazi_scion": "牺牲此生物：加{C}。",
    "w_1_1_pegasus_flying": "飞行", "r_4_4_bird_flying": "飞行", "r_5_5_dragon_flying": "飞行",
    "g_5_5_wurm_trample": "践踏", "c_6_12_a_construct_trample": "践踏",
    "w_1_1_warrior_vigilance": "警戒", "g_2_2_cat_warrior_forestwalk": "树林行者",
    "gw_1_1_human_soldier_training": "训导",
    "c_1_1_a_snake_poison": "每当此生物对牌手造成伤害时，该牌手得到一个中毒指示物。",
    "w_4_4_angel_flying_vigilance": "飞行，警戒",
    "b_1_1_faerie_rogue_flying": "飞行",
    "c_2_1_a_construct_flying_ballistic_boulder": "飞行",
    "c_2_1_a_robot_hero_flying": "飞行",
    "r_1_1_goblin_haste": "敏捷",
    "r_3_1_e_elemental_haste": "敏捷",
    "w_1_1_bird_flying": "飞行",
    "w_2_2_griffin_flying": "飞行",
    "w_4_4_angel_flying": "飞行",
    "c_1_1_spirit_noblock": "此衍生物不能阻挡非精怪生物，也不能被非精怪生物阻挡。",
    "bg_1_1_pest_attack_gain": "每当此衍生物攻击时，你获得1点生命。",

    "b_1_1_assassin_menace": "威慑",
    "ub_1_1_faerie_flying": "飞行",
    "wb_1_1_cleric_deathpact_return": "{3}{W}{B}{B}，{T}，牺牲此衍生物：将一张名称为亡约天使的牌从你的坟墓场移回战场。",
    "rg_1_1_dragon_flying_devour": "飞行，吞噬2",
    "b_2_1_spider_menace_reach": "威慑，延势",
    "icingdeath_frost_tongue": "佩带此武具的生物得+2/+0。每当佩带此武具的生物攻击时，横置目标由防御牌手操控的生物。佩带{2}",
    "r_1_1_devil_dies_dmg": "当此衍生物死去时，它对任意一个目标造成1点伤害。",
    "w_3_3_spirit_flying": "飞行",
    "r_0_1_elemental_rekindling_phoenix": "在你的维持开始时，牺牲此衍生物，并将目标名称为复焰凤凰的牌从你的坟墓场移回战场。它获得敏捷异能直到回合结束。",
    "w_1_1_cat_soldier_vigilance": "警戒",
    "wb_1_1_spirit_flying": "飞行",
    "c_1_1_a_thopter_flying": "飞行", "w_1_1_soldier_lifelink": "系命",
    "c_0_1_eldrazi_spawn_sac": "牺牲此生物：加{C}。",
    "c_a_mutagen": "{1}，{T}，牺牲此神器：在目标由你操控的生物上放置一个+1/+1指示物。只能于法术时机启动。",
    "g_1_2_spider_reach": "延势",
    "c_a_map_explore": "{1}，{T}，牺牲此神器：目标由你操控的生物勘察。只能于法术时机启动。",
    "g_2_2_bird_landfall_pump": "地落～每当地在你的操控下进场时，此生物得+1/+0直到回合结束。",
    "b_0_1_wizard_noncreature_ping": "每当你施放非生物咒语时，此生物对每位对手各造成1点伤害。",
    "b_2_1_villain_menace": "威慑", "r_2_2_soldier_firebending_1": "御火术1",
    "c_a_blood_draw": "{1}，{T}，弃一张牌，牺牲此神器：抓一张牌。",
    "w_1_1_spirit_flying": "飞行", "b_1_1_bat_flying": "飞行", "u_1_1_faerie_flying": "飞行",
    "g_3_3_dinosaur_trample": "践踏", "w_1_1_vampire_lifelink": "系命",
    "r_1_1_mercenary_pump_sorcery": "{T}：目标由你操控的生物得+1/+0直到回合结束。只能于法术时机启动。",
    "c_a_lander_sac": "{2}，{T}，牺牲此神器：从你的牌库中搜寻一张基本地牌，将之横置放进战场，然后洗牌。",
    "c_a_junk": "{T}，牺牲此神器：放逐你的牌库顶牌。本回合中，你可以使用该牌。只能于法术时机启动。",
    "c_a_equipment_axe": "佩带此武具的生物得+1/+0。佩带{2}",
    "c_0_0_a_vehicle_flying_bear_crew_2": "飞行。你每操控一个熊，此生物便得+1/+1。搭载2",
    "c_1_1_a_insect_flying": "飞行", "b_4_1_skeleton_menace": "威慑",
    "b_4_4_god_horror_deathtouch_the_atropal": "死触", "b_1_1_rat_noblock": "此生物不能阻挡。",
    "c_1_1_a_phyrexian_mite_toxic_noblock": "下毒1。此生物不能阻挡。",
    "g_4_4_rhino_trample": "践踏", "w_2_2_knight_first_strike": "先攻",
    "questing_role": "所结附的生物具有寻水兽的所有异能。",
    "u_1_1_bird_scout_redwing_flying": "飞行。每当红翼攻击时，刺探1。", "w_2_2_knight_vigilance": "警戒",
    "b_2_2_zombie_decayed": "腐朽", "cursed_role": "所结附的生物基础力量与防御力为1/1。",
    "royal_role": "所结附的生物得+1/+1且具有守护{1}。",
    "wicked_role": "所结附的生物得+1/+1。当此灵气从战场置入坟墓场时，每位对手各失去1点生命。",
}


def support(scripts, tokens, zh, literal):
    from modular import localized
    text = localized()
    lines = ["// Generated by entry_profiles.support. Internal use only.",
             "pub static GENERATED: &[(&str, Printing)] = &["]
    contraptions = json.loads((HERE / "contraptions211.json").read_text(encoding="utf8"))
    for line in (HERE / "entry_generated.jsonl").read_text(encoding="utf8").splitlines():
        row = json.loads(line)
        n = row["name"]
        if n in contraptions:
            if scripts.get(n) or not contraptions[n].startswith("Name:"+n+"\n"):
                raise ValueError("Review Contraption source " + n)
            script = contraptions[n]
        else:
            script, = scripts[n]
        if digest(script) != row["sha"] or zh[n] != row["zh"]:
            raise ValueError("Recheck generated identity "+n)
        rules = literal(text[n].replace("\\n","\n").strip())
        lines.append(f'({literal(row["key"])}, Printing {{ name:{literal(n)}, zh:{literal(zh[n])}, '
                     f'script:{literal(script)}, copy_rules:{rules}, self_trigger:{rules}, target_text:{rules}, '
                     'chain:None, aura:None, damage:"", activation:None, modal:None, removal:"", pump:None, '
                     'token:None, payment:"", alternate:false, draw_activation:None, mana_risk:None }),')
    lines.append("];\npub static ENTRY_TOKENS: &[TokenSpec] = &[")
    for k, info in templates()["templates"].items():
        s = tokens[k].strip()
        if digest(s) != info["sha"]:
            raise ValueError("Recheck token "+k)
        if k == "b_e_curse_selenia2":
            # Only the cursed player loses double life, even across four seats.
            s = s.replace("ValidPlayer$ Enchanted", "ValidPlayer$ Player.EnchantedBy")
        if k == "sorcerer_role":
            # The pinned template grants the attack trigger but omits the bonus.
            s = s.replace("AddTrigger$ TrigAttack", "AddPower$ 1 | AddToughness$ 1 | AddTrigger$ TrigAttack")
            s = s.replace("Enchanted creature has", "Enchanted creature gets +1/+1 and has")
        if k == "dungeon_of_the_mad_mage":
            # Each exiled card may be played now, at normal cost. Do not grant a persistent permission.
            s = s.replace(
                "SVar:DBRunestonePlay:DB$ Effect | RememberObjects$ Remembered | StaticAbilities$ SPlayOne | Duration$ Permanent | SubAbility$ DBCleanup\nSVar:SPlayOne:Mode$ Continuous | Affected$ Card.IsRemembered | AffectedZone$ Exile | MayPlay$ True | MayPlayLimit$ 1 | EffectZone$ Command",
                "SVar:DBRunestonePlay:DB$ Play | Defined$ Remembered | Amount$ All | Optional$ True | SubAbility$ DBCleanup")
        if k == "undercity":
            # Apply counters as the creature enters. Shuffle even if the reveal found no creature.
            s = s.replace(
                "RestRandomOrder$ True | RememberChanged$ True | SubAbility$ DBThroneCounters\nSVar:DBThroneCounters:DB$ PutCounter | Defined$ Remembered | CounterType$ P1P1 | CounterNum$ 3 | SubAbility$ DBThroneHex",
                "RestRandomOrder$ True | RememberChanged$ True | WithCounters$ P1P1 | WithCountersAmount$ 3 | SubAbility$ DBThroneHex")
            s = s.replace(
                "SVar:DBThroneClean:DB$ Cleanup | ClearRemembered$ True",
                "SVar:DBThroneClean:DB$ Cleanup | ClearRemembered$ True | SubAbility$ DBThroneShuffle\nSVar:DBThroneShuffle:DB$ Shuffle | Defined$ You")
        rule = literal(RULES.get(k, ""))
        lines.append(f'TokenSpec {{ child:None, key:{literal(k)}, script:{literal(s)}, zh:{literal(info["name"])}, '
                     f'colors:{info["colors"]}, keywords:{rule}, rule:{rule} }},')
    lines.append("];\npub fn entry_keys(name: &str) -> &'static [&'static str] {\n    match name {")
    for name, keys in templates()["sources"].items():
        lines.append(f"        {literal(name)} => &{json.dumps(keys)},")
    lines.append("        _ => &[],\n    }\n}\n")
    return "\n".join(lines)

# Atlas token text
RULES.update({
    "avacyn": "飞行，警戒，不灭",
    "b_2_2_a_alien_angel_fs_vigil_hide": "先攻，警戒。每当对手施放生物咒语时，此衍生物直到回合结束都不是生物。",
    "b_3_3_wraith_menace": "威慑",
    "b_6_6_demon_flying_trample_upkeep_sac": "飞行，践踏。在你的维持开始时，牺牲另一个生物。若你无法如此作，此衍生物对你造成6点伤害。",
    "c_0_2_a_thopter_flying_ornithopter": "飞行",
    "c_0_4_a_wall_defender": "守军",
    "g_2_2_alien_salamander_islandwalk": "海岛行者",
    "g_3_3_mutant_deathtouch": "死触",
    "galactus": "飞行，践踏。每当此生物攻击时，消灭目标地。",
    "huntsman_role": "结附于生物。所结附的生物得+1/+1且具有「{T}：加{G}」。",
    "r_2_2_weird_spellgorger": "每当你施放非生物咒语时，在此生物上放置一个+1/+1指示物。",
    "r_2_3_demon_berserker_menace": "威慑",
    "smaug": "飞行，敏捷。当史矛革死去时，派出十四个珍宝衍生物。",
    "u_2_2_bird_flying": "飞行",
    "u_8_8_kraken_hexproof": "辟邪",
    "w_0_1_human_no_phase_in": "永久物不能跃回。",
    "w_1_1_human_doctor_discount": "你施放的博士咒语减少{1}来施放。",
    "w_1_1_human_noble_vanishing_prevent": "消退3。防止将对它造成的所有伤害。",
    "w_1_1_human_ward_2": "守护{2}",
    "w_2_2_horse_doctor_horsemanship": "由你操控的博士具有马术。"
})

# Terra token text
RULES.update({
    "b_1_1_assassin_lose_game": "每当此衍生物对任一牌手造成战斗伤害时，该牌手输掉这盘游戏。",
    "b_1_1_nightmare_exile_counter": "在你回合的战斗开始时，若本回合中曾有牌被放逐，则在此衍生物上放置一个+1/+1指示物。",
    "b_1_1_rat_deathtouch": "死触",
    "b_1_1_rat_lifelink": "系命",
    "b_1_1_spawn_of_azar_swampwalk": "沼泽行者",
    "b_1_1_vampire_lifelink": "系命",
    "b_1_2_a_phyrexian_wurm_deathtouch": "死触",
    "b_2_1_a_phyrexian_wurm_lifelink": "系命",
    "b_2_1_bat_flying": "飞行",
    "b_2_2_knight_flanking_pro_white_haste": "侧面攻击，反白保护，敏捷",
    "b_2_2_vampire_flying": "飞行",
    "b_2_3_vampire_flying_lifelink": "飞行，系命",
    "b_3_3_beast_deathtouch": "死触",
    "b_e_curse_aura": "结附于牌手。在你的维持开始时，你失去1点生命。",
    "b_e_curse_selenia2": "结附于牌手。如果所结附的牌手将失去生命，则改为失去两倍于该数量的生命。",
    "bg_2_2_wolf_dies_loyalty": "当此衍生物死去时，在每个由你操控的贾路上各放置一个忠诚指示物。",
    "bg_3_3_frog_legendary_keimi": "每当你施放结界咒语时，每位对手各失去1点生命，且你获得1点生命。",
    "c_1_1_a_phyrexian_serpent_squirrel_toskis_coil": "每当此生物对任一牌手造成战斗伤害时，抓一张牌。",
    "c_1_1_a_tetravite_flying": "飞行。此衍生物不能被结附。",
    "c_2_2_a_drone_deathtouch_drain": "死触。当此衍生物离开战场时，每位对手各失去2点生命，且你获得2点生命。",
    "c_3_2_shapeshifter_changeling": "化形",
    "c_3_3_a_golem_flying": "飞行",
    "c_3_3_a_golem_trample": "践踏",
    "c_3_3_a_golem_vigilance": "警戒",
    "c_3_3_a_phyrexian_wurm_deathtouch": "死触",
    "c_3_3_a_phyrexian_wurm_lifelink": "系命",
    "c_3_3_a_vehicle_the_blackjack_flying": "飞行，搭载2",
    "c_4_3_a_spacecraft_illusion_flying": "飞行",
    "c_a_banana_mana_gain": "{T}，牺牲此衍生物：加{R}或{G}。你获得2点生命。",
    "c_a_best_shell_destroy": "{T}，牺牲此衍生物：消灭目标力量最大的生物。",
    "c_a_book_tamiyos_notebook": "你施放的咒语减少{2}来施放。{T}：抓一张牌。",
    "c_a_ferozs_ban": "生物咒语增加{2}来施放。",
    "c_a_replicated_ring_snow": "{T}：加一点任意颜色的法术力。",
    "c_a_shell_dmg": "{T}，牺牲此衍生物：它对任意一个目标造成2点伤害。",
    "c_a_star_buff": "{T}，牺牲此衍生物：目标生物获得死触与不灭异能直到回合结束。",
    "c_l_sanctum": "{T}：加一点任意颜色的法术力。",
    "g_1_1_faerie_scryb_sprites": "飞行",
    "g_2_2_badger_giant": "每当此衍生物进行阻挡时，它得+2/+2直到回合结束。",
    "g_2_2_cat_haste": "敏捷",
    "g_3_1_dog_vigilance": "警戒",
    "g_4_4_beast_trample": "践踏",
    "g_x_x_dinosaur_trample": "践踏",
    "g_x_x_treefolk_reach_lands": "延势。此衍生物的力量和防御力各等同于由你操控的地数量。",
    "nalaar_aetherjet": "飞行，搭载2",
    "r_1_1_alien_haste_attacks": "敏捷。此衍生物每次战斗若能攻击，则必须攻击。",
    "r_1_1_monk_prowess": "灵技",
    "r_2_2_human_knight_trample_haste": "践踏，敏捷",
    "rg_2_2_satyr_haste": "敏捷",
    "rg_4_4_beast_trample": "践踏",
    "rg_5_4_dragon_spirit_sac": "当此衍生物造成伤害时，牺牲之。",
    "rw_1_2_human_rogue_haste_ping": "敏捷。当此衍生物进场时，它对任意一个目标造成1点伤害。",
    "rw_2_1_human_cleric_lifelink_haste": "系命，敏捷",
    "rw_2_2_dinosaur_flying_haste": "飞行，敏捷",
    "rw_3_1_human_warrior_trample_haste": "践踏，敏捷",
    "tiny": "践踏",
    "u_1_1_ninja_unblockable": "此衍生物不能被阻挡。",
    "u_1_1_spirit_flying": "飞行",
    "u_1_2_moonfolk_flying": "飞行",
    "u_2_2_illusion_sacrifice_when_targeted": "当此衍生物成为咒语的目标时，牺牲之。",
    "u_2_2_spirit_vigilance_draw_counter": "警戒。每当你抓一张牌时，在此衍生物上放置一个+1/+1指示物。",
    "u_4_4_elemental_bird_flying": "飞行",
    "u_8_8_leviathan_hexproof": "辟邪",
    "u_rhystic_study": "每当任一对手施放咒语时，除非该牌手支付{1}，否则你可以抓一张牌。",
    "u_x_x_dog_illusion": "此衍生物的力量与防御力各等同于你手牌数量的两倍。",
    "u_x_x_shark_flying": "飞行",
    "u_x_x_spirit_flying": "飞行",
    "ub_2_3_nightmare_exile_top": "每当此衍生物攻击或阻挡时，每位对手各放逐其牌库顶的两张牌。",
    "volos_journal": "辟邪。每当你施放生物咒语时，记下该咒语的一个尚未为沃洛的日志记下的生物类别。",
    "w_0_4_wall_defender_flying": "守军，飞行",
    "w_1_1_cat_loyalty": "{T}：在每个由你操控的鹏洛客上各放置一个忠诚指示物。",
    "w_2_2_cat_soldier_ajanis_pridemate": "每当你获得生命时，在此衍生物上放置一个+1/+1指示物。",
    "w_2_2_fox_vigilance": "警戒",
    "w_2_2_knight_pro_red": "反红保护",
    "w_2_2_samurai_double_strike": "连击",
    "w_3_1_spirit_flying": "飞行",
    "w_aura_mask": "结附于永久物。替身甲",
    "wubrg_3_3_kavu_trample": "践踏"
})

# Multi-face and level token text
RULES.update({
    "b_6_6_demon_flying": "飞行",
    "c_a_equipment_sword": "佩带此武具的生物得+1/+1。\n佩带{2}",
    "w_0_4_wall_defender": "守军",
    "wb_1_1_inkling_flying": "飞行",
    "wu_4_4_sphinx_flying_vigilance": "飞行，警戒"
})

# Transform and modal tokens
RULES.update({
    "b_1_1_wolf_deathtouch": "死触",
    "b_3_3_a_robot_ravage": "威慑，死触",
    "br_3_6_avatar_haste_attack_damage": "敏捷\n每当此衍生物攻击时，它对每位对手各造成3点伤害。",
    "g_0_2_plant_defender": "守军",
    "gw_3_3_phyrexian_hydra_lifelink": "系命",
    "gw_3_3_phyrexian_hydra_reach": "延势",
    "r_2_2_goblin_shaman_attack_treasure": "每当此衍生物攻击时，派出一个珍宝衍生物。",
    "r_4_4_dragon_flying_firebending": "飞行，御火术4",
    "rw_3_2_warrior_pack": "每当此衍生物和至少一个其他生物衍生物攻击时，在此衍生物上放置一个+1/+1指示物。",
    "u_1_1_kraken_trample": "践踏",
    "u_2_2_a_robot_laserbeak": "飞行，辟邪",
    "w_4_4_spirit_flying": "飞行",
    "w_x_x_a_gnome_soldier": "此衍生物的力量和防御力各等同于由你操控的神器和／或生物的数量。"
})

RULES["r_a_feather_phoenix_return"] = "{1}，牺牲此衍生物：将目标凤凰牌从你的坟墓场横置移回战场。"

RULES["mana_confluence"] = "{T}，支付1点生命：加一点任意颜色的法术力。"
