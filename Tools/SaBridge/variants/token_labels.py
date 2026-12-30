"""Presentation for auxiliary tokens, including those absent from the base worker."""
import json
import re

NAMES = dict(zip(
    "Pizza Warrior Soldier Goblin Faerie_Spy Rogue Balloon Human_Rogue Horror Scarecrow Golem Eldrazi Hat Entropy Elf Antelope Elemental Performer Assassin Snake Alien_Angel Pirate Zombie Dalek Demon Construct Gnome Sliver Black_Lotus Food Treasure Omenpath Plant Butterfly Saproling Ooze Wolf Cat Rhino Planeswalker Devil Dragon Shapeshifter Goat Clown_Robot Rabbit Spirit Alien Angel Knight Covert_Sunglasses Skeleton Fighter Cleric Wizard Attendee Human_Wizard Yellow_Hat Incubator_Dark_Confidant Beeble Beast Wurm Octopus".split(),
    "披萨 战士 士兵 鬼怪 仙灵间谍 浪客 气球 人类浪客 惊惧兽 稻草人 魔像 奥札奇 帽子 熵 妖精 羚羊 元素 演艺人 杀手 蛇 外星人天使 海盗 灵俑 戴立克 恶魔 构装体 侏儒 裂片妖 黑莲花 食物 珍宝 预兆路 植物 蝴蝶 腐生物 流浆 狼 猫 犀牛 鹏洛客 魔鬼 龙 变形兽 山羊 小丑机器人 兔 精怪 外星人 天使 骑士 隐秘墨镜 骷髅妖 战士 僧侣 法术师 参与者 人类法术师 黄帽子 孵化中的黑暗亲信 哔宝 野兽 亚龙 章鱼".split(), strict=True))
KEYWORDS = {"Shroud":"帷幕", "Defender":"守军", "Trample":"践踏", "First Strike":"先攻", "Annihilator:1":"歼灭1",
            "Flying":"飞行", "Hexproof":"辟邪", "Equip:2":"佩带{2}", "Landwalk:Forest":"树林行者", "Deathtouch":"死触",
            "Menace":"威慑", "Haste":"敏捷", "Vigilance":"警戒", "Equip:2 WU":"佩带{2}{W/U}", "Lifelink":"系命",
            "Changeling":"化形", "ETBReplacement:Other:PowerRoll":""}
RULES = {
    "mtgb_pizza":"{2}，{T}，牺牲此衍生物：你获得6点生命。",
    "mtgb_warrior":"懦夫不能阻挡战士。",
    "r_1_1_goblin_cant_block":"此衍生物不能阻挡。",
    "mtgb_spy":"每当此衍生物对牌手造成战斗伤害时，抓一张牌。",
    "c_a_hat_rabbit":"{1}，{T}，牺牲此神器：派出一个1/1白色兔衍生生物。",
    "c_e_entropy_chaos":"牺牲此结界：引发混沌。只能于法术时机起动。",
    "b_2_2_a_alien_angel_fs_vigil_hide":"每当对手施放生物咒语时，此衍生物不再是生物直到回合结束。",
    "b_6_6_demon_flying_trample_upkeep_sac":"在你的维持开始时，牺牲另一个生物。若你无法如此作，此衍生物对你造成6点伤害。",
    "c_a_black_lotus":"{T}，牺牲黑莲花：加三点任一单色的法术力。",
    "c_a_food_sac":"{2}，{T}，牺牲此衍生物：你获得3点生命。",
    "c_a_treasure_sac":"{T}，牺牲此衍生物：加一点任意颜色的法术力。",
    "c_e_omenpath_planeswalk":"牺牲此结界：时空换境。只能于法术时机起动。",
    "r_1_1_devil_dies_dmg":"当此衍生物死去时，它对任意一个目标造成1点伤害。",
    "mtgb_covert":"佩带此武具的生物不能被阻挡。",
    "mtgb_hat":"佩带此武具的生物得+4/+4且具有系命。",
    "mtgb_confidant":"在你的维持开始时，展示你的牌库顶牌并将它置于你手上。你失去等同于其法术力值的生命。",
}


def specs(folder):
    for key, script in json.loads((folder / "tokens.json").read_bytes()).items():
        if key.startswith("@card:"):
            continue
        name = script.splitlines()[0][5:].removesuffix(" Token").replace(" ", "_")
        words = "，".join(filter(None, (KEYWORDS[k] for k in re.findall("^K:(.*)$", script, re.M))))
        colors = re.findall("^Colors:(.*)$", script, re.M)
        mask = sum(1 << i for i, c in enumerate(("white","blue","black","red","green"))
                   if colors and c in colors[0].split(","))
        yield key, script, NAMES[name], mask, words, "\n".join(filter(None, (words, RULES.get(key))))
