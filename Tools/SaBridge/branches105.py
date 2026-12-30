"""Alternate zones, timing and replacement effects in the fixed nonland scope."""
from hashlib import sha256
from complex_mana import SCOPE
import viconia
TAGS={
    "Jaheira, Harper Emissary":("Specialize","{2}","精进{2}。"),
    "Karlach, Raging Tiefling":("Specialize","{6}","精进{6}。也可以从坟墓场启动。"),
    "Wilson, Bear Comrade":("Specialize","{4}","精进{4}。"),
    "Old Fogey":("Fogey","",""),
    "Gorm the Great":("NamedPartner","","搭档：目标牌手可以从其牌库中搜寻搭档牌，展示该牌，置于手上，然后洗牌。"),
    "Jegantha, the Wellspring":("Companion","","行侣"),
    "Zephyrim":("MiracleSquad","2","奇迹：你可以支付{1}{W}施放此牌，并可另外支付小队费用。"),
    "Surging Sentinels":("Ripple","4","涟波4：你可以展示牌库顶四张牌，免费施放其中任意数量的同名牌，将其余牌以任意顺序置于牌库底。"),
    "Serum Powder":("Powder","",""),
    "Desperate Ritual":("Splice","1 R","通联古咒"),
    "Gleemox":("DeckZero","",""),
    "Lys Alana Dignitary":("Behold","2","选择一个由你操控的妖精，或展示手上的一张妖精牌"),
    "Panglacial Wurm":("SearchCast","5 G G","搜寻牌库期间可施放此牌。"),
    "Titania, Rugged Rumbler":("EitherWard","2","弃一张牌"),
    "Bloodbraid Challenger":("CascadeEscape","3 R G","倾曳，放逐牌库顶的牌，直到放逐一张法术力值较小的非地牌。你可以免费施放该牌。"),
    "Lunar Hatchling":("LandEscape","4 G U",""),
    "Fanatic of Rhonas":("Eternalize","2 G G","永生：派出此牌的复制品，它额外具有灵俑类别，且为黑色 4/4，没有法术力费用。"),
    "Imperial Hullbreachers":("Squad","2","小队，派出等同于支付小队费用次数的衍生物，均为此生物的复制品。"),
    "Ruthless Radrat":("GraveSquad","4","小队，派出等同于支付小队费用次数的衍生物，均为此生物的复制品。"),
    "Axebane Ferox":("Evidence","4","守护，搜证4。除非该咒语或异能的操控者从其坟墓场放逐法术力值合计至少为4的牌，否则反击之。"),
    "Spectral Snatcher":("DiscardWard","","守护，除非该咒语或异能的操控者弃一张牌，否则反击之。"),
    "Chorus of the Conclave":("ExtraMana","","施放生物咒语时可额外支付法术力。每支付一点，该生物便额外带一个+1/+1指示物进战场。"),
    "Brotherhood Ambushers":("Freerunning","3 B","自由奔跑"),
    "Amazing Spider-Girl":("WebSlinging","2 W","将一个由你操控的已横置生物移回其拥有者手上"),
    "Abomination, World Ravager":("Mayhem","4 R","从坟墓场施放"),
    "Greater Mossdog":("Dredge","3","发掘3"),
    "Defensive Formation":("Assign","","由你分配攻击你的生物造成的战斗伤害。"),
    "Cunning Giant":("Redirect","","你可以改为将战斗伤害分配给防御牌手操控的一个生物。"),
    "Harbinger of Spring":("Soulshift","4","转生4：你可以将目标法术力值不大于4的精怪牌从你的坟墓场移回你手上。"),
}
def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name==viconia.NAME:
        if sha256(script.encode()).hexdigest()!=viconia.FRONT:return
        target,cost,text="Specialize","{2}","精进{2}。"
    else:
        if name not in TAGS or sha256(script.encode()).hexdigest()!=SCOPE[name]:return
        target,cost,text=TAGS[name]
    keys=[s[2:] for s in lines if s.startswith("K:")]
    creature="Creature" in lines[2][6:].split()
    cases=["catalog_modular::event_and_effects"]
    if creature:cases.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    if 'Legendary' in lines[2]:cases.append("catalog_legend::keep_one_same_name_per_controller")
    if 'Menace' in keys:cases.append("catalog_menace::menace_requires_a_group_or_no_block")
    if target=="Fogey":
        creature=True
        cases.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    if target=="NamedPartner":
        cases.append("catalog_combat::mandatory_block_declarations")
    if target=="LandEscape":
        cases.append("catalog_cycling::pay_discard_respond_draw_or_search")
    extra={}
    if target=="Fogey":
        extra["triggerTexts"]={
            "ECHO":"回响：除非支付{G}{G}，否则牺牲老顽固。",
            "CUMULATIVE_UPKEEP":"累积维持：放置一个岁月指示物，每个岁月指示物支付{1}，否则牺牲老顽固。",
            "FADING":"消退：移去一个消退指示物。若无法移去，牺牲老顽固。",
            "RAMPAGE":"狂暴2：除第一个阻挡者以外，每个阻挡者使此生物得+2/+2直到回合结束。",
            "FLANKING":"侧面攻击：不具侧面攻击的阻挡生物得-1/-1直到回合结束。",
        }
    if target=="Eternalize":
        cases.append("catalog_lands::every_source_enters_and_produces_exact_printed_mana")
        cases.append("catalog_lifecycle::keyword_windows")
        extra.update(lifecycle=target,handCycle=[])
    return dict(**extra,kind="Modular",event="zone_windows",target=target,keys=keys,cost=cost,ops=[[target,4 if target=="Soulshift" else 0,0]],trigger=text,auto=[],creature=creature,requires=sorted(cases),lines=lines[1:4])
