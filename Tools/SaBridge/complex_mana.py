"""Reviewed producers with nontrivial costs. The frozen scope alone never admits a card."""
import hashlib
import json
from pathlib import Path

SCOPE=json.loads(Path(__file__).with_name('nonland_213.json').read_bytes())
# A mode is output (one per alternative), input mana, cost operation, visible label.
# Outputs are independently specified, not inferred from the SA parser under test.
MODES={
    "Blacker Lotus":"*4 - exile {T}，放逐此牌",
    "Bloom Tender":"G - vivid {T}，按己方永久物的颜色产费",
    "Bog Witch":"BBB B discard {B}，{T}，弃一张牌",
    "Charmed Pendant":"BG - mill {T}，磨一张牌，按其有色法术力符号产费",
    "Deranged Assistant":"C - mill {T}，磨一张牌",
    "Doubling Cube":"G 3 double {3}，{T}，将剩余的各类法术力加倍",
    "Elvish Spirit Guide":"G - guide 从手牌放逐此牌",
    "Grinning Ignus":"CCR R return {R}，将此牌移回手上（仅限法术时机）",
    "Kozilek's Translator":"C - life 支付1点生命（每回合限一次）",
    "Manaforge Cinder":"B/R 1 filter {1}（每回合限三次）",
    "Manakin and Millikin":"CC - mill {T}，磨一张牌",
    "Millikin":"C - mill {T}，磨一张牌",
    "Mox Jasper":"* - dragon {T}（须操控龙）",
    "Simian Spirit Guide":"R - guide 从手牌放逐此牌",
    "Skirge Familiar":"B - discard 弃一张牌",
    "Three Tree Mascot":"* 1 filter {1}（每回合限一次）",
    "Wall of Roots":"G - wall 放置一个-0/-1指示物（每回合限一次）",
    "Adarkar Unicorn":"U - upkeep {T}（仅限累积维持）|CU - upkeep {T}（仅限累积维持）",
    "Creeping Peeper":"U - enchant {T}（仅限结界咒语、开门或翻回正面）",
    "Cultivator Drone":"C - colorless {T}（仅限无色咒语、无色异能或含{C}的费用）",
    "Delighted Halfling":"C - plain {T}|* - legendary {T}（仅限传奇咒语，且不能被反击）",
    "Elfhame Druid":"G - plain {T}|GG - kicked {T}（仅限已增幅咒语）",
    "Hermitic Herbalist":"* - plain {T}|*2 - lesson {T}（仅限课程咒语）",
    "Hydro-Channeler":"U - inst {T}（仅限瞬间或法术）|* 1 inst {1}，{T}（仅限瞬间或法术）",
    "Intrepid Stablemaster":"G - plain {T}|*2 - mount {T}（仅限坐骑或载具咒语）",
    "Jeweled Lotus":"*3 - commander {T}，牺牲此牌（仅限指挥官咒语）",
    "Karfell Harbinger":"U - inst {T}（仅限预示、瞬间或法术）",
    "Master of Dark Rites":"BBB - cleric {T}，牺牲另一个生物（仅限吸血鬼、僧侣或恶魔咒语）",
    "Overgrown Zealot":"* - plain {T}|*2 - turnup {T}（仅限翻回正面）",
    "Qarsi Deceiver":"C - morph {T}（仅限面朝下的生物咒语、变身或显化翻面）",
    "Quinjet Technician":"R - plain {T}|RR - powerup {T}（仅限充能异能）",
    "Rosheen Meanderer":"CCCC - x {T}（仅限含{X}的费用）",
    "Steelswarm Operator":"U - artifact {T}（仅限神器咒语）|UU - activate {T}（仅限神器异能）",
    "Thieving Varmint":"*2 - foreign {T}，支付1点生命（仅限他人拥有的咒语）",
    "Tin Street Gossip":"RG - facedown {T}（仅限面朝下的咒语或翻回正面）",
    "Unblinking Observer":"U - inst {T}（仅限惊扰、瞬间或法术）",
    "Volshe Tideturner":"U - inst {T}（仅限瞬间、法术或已增幅咒语）",
    "Ashnod's Altar":"CC - sacrifice 牺牲一个生物",
    "Diamond Lion":"*3 - empty {T}，弃掉手牌并牺牲此牌",
    "Krark-Clan Ironworks":"CC - scrap 牺牲一个神器",
    "Krark-Clan Stoker":"RR - scrap {T}，牺牲一个神器",
    "Lion's Eye Diamond":"*3 - empty 弃掉手牌并牺牲此牌",
    "Overeager Apprentice":"BBB - apprentice 弃一张牌并牺牲此牌",
    "Phyrexian Altar":"* - sacrifice 牺牲一个生物",
    "Skirk Prospector":"R - goblin 牺牲一个鬼怪",
    "Wild Cantor":"* - self 牺牲此牌",
    "Citanul Stalwart":"* - tap {T}，横置另一个神器或生物",
    "Gene Pollinator":"* - permanent {T}，横置另一个永久物",
    "Heritage Druid":"GGG - elves 横置三个未横置的妖精",
    "Jaspera Sentinel":"* - tap {T}，横置另一个生物",
    "Loam Dryad":"* - tap {T}，横置另一个生物",
    "Relic of Legends":"* - plain {T}|* - legend 横置一个传奇生物",
    "Saruli Caretaker":"* - tap {T}，横置另一个生物",
    "Seton, Krosan Protector":"G - druid 横置一个德鲁伊",
    "Springleaf Drum":"* - tap {T}，横置一个生物",
    "Supportive Parents":"* - pair 横置两个未横置的生物",
    "Cadaverous Bloom":"BB - exilehand 从手牌放逐一张牌|GG - exilehand 从手牌放逐一张牌",
    "Whisperer of the Wilds":"G - plain {T}|GG - ferocious {T}（须操控力量至少为4的生物）",
    "Generator Servant":"CC - haste {T}，牺牲此牌（所施放的生物本回合获得敏捷）",
}

def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in MODES or hashlib.sha256(script.encode()).hexdigest()!=SCOPE[name]:
        return
    modes=[row.split(' ',3) for row in MODES[name].split('|')]
    assert len(modes)==sum(l.startswith('A:AB$ Mana') for l in lines)
    ops=[]
    labels={}
    for i,(out,cost,op,text) in enumerate(modes):
        labels[str(i)]=text
        ops.append([out, int(cost) if cost.isdigit() else int(cost!='-'),int('{T}' in text)])
    creature="Creature" in lines[2].split(':')[1].split()
    requires=["catalog_modular::event_and_effects"]
    if creature:
        requires.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    return dict(kind="Modular",event="costed_mana",target="ManaCosts",keys=[s[2:] for s in lines if s.startswith("K:")],
                cost=",".join(m[2] for m in modes),ops=ops,triggerTexts=labels,trigger="",auto=[],
                creature=creature,requires=sorted(requires),lines=lines[1:4],modes=modes)
