"""Compose verified ETB, attack, spell and draw effects for this fixed cohort."""
from hashlib import sha256
from complex_mana import SCOPE

TAGS={
  "Ardent Soldier":"Kicker", "Kavu Primarch":"Kicker",
  "Narnam Renegade":"Revolt", "Swooping Protector":"Shield",
  "Dalkovan Packbeasts":"Mobilize", "Dragonback Lancer":"Mobilize", "Shock Brigade":"Mobilize",
  "Hungry Graffalon":"Increment", "Cuboid Colony":"Increment",
  "Force of Savagery":"ZeroToughness", "Icehide Golem":"Snow", "Simic Initiate":"Graft",
  "Feaster of Fools":"Devour","Shimatsu the Bloodcloaked":"Devour",
  "Ardent Plea":"Cascade","Feral Throwback":"Provoke",
  "Lantern of Undersight":"Bottom","Rograkh, Son of Rohgahh":"Partner",
  "Riveteers Decoy":"Blitz",
}
TEXT={
 "Increment":"若为施放该咒语支付的法术力多于此生物的力量或防御力，在此生物上放一个+1/+1指示物。",
 "Mobilize":"派出相应数量的1/1红色战士衍生生物，它们为横置且正进行攻击。下个结束步骤开始时牺牲它们。",
 "Graft":"你可以从此生物上将一个+1/+1指示物移到进场的生物上。",
 "Devour":"吞噬，选择要牺牲的永久物。",
 "Provoke":"挑衅，你可以重置目标生物，使其本回合若能阻挡此生物便须阻挡。",
 "Cascade":"倾曳，放逐牌库顶的牌直到放逐一张法术力值较小的非地牌。你可以免费施放该牌。",
 "Blitz":"急袭，获得敏捷。死去时抓一张牌，在下一个结束步骤开始时牺牲它。"
}
def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in TAGS or sha256(script.encode()).hexdigest()!=SCOPE[name]:return
    target=TAGS[name]
    keys=[s[2:] for s in lines if s.startswith("K:")]
    cost=next((k.partition(':')[2] for k in keys if k.startswith(target+':')),"")
    creature="Creature" in lines[2][6:].split()
    cases=["catalog_modular::event_and_effects"]
    if target=="Devour":cases.append("catalog_entry_counters::entry_choices")
    if "Exalted" in keys:cases.append("catalog_auto::paired_keyword_effects")
    if "Flash" in keys:cases.append("catalog_static::flash_only_with_priority_and_enough_mana")
    if "Convoke" in keys:cases.append("catalog_convoke::each_assisted_spell_pays_once")
    if creature and "Legendary" in lines[2]:cases.append("catalog_legend::keep_one_same_name_per_controller")
    if creature:
        cases.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    if "Menace" in keys:cases.append("catalog_menace::menace_requires_a_group_or_no_block")
    return dict(kind="Modular",event="combined102",target=target,keys=keys,cost=cost,ops=[[target,int(cost.split(":")[0]) if target=="Devour" else 0,0]],
                trigger=TEXT.get(target,""),auto=[],creature=creature,requires=sorted(cases),lines=lines[1:4])
