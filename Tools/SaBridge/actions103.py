"""Hand abilities, assisted casting, alternate payments and spell mana."""
from hashlib import sha256
from complex_mana import SCOPE

def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in SCOPE or sha256(script.encode()).hexdigest()!=SCOPE[name]:return
    keys=[s[2:] for s in lines if s.startswith("K:")]
    cost=''
    if name=="Drift of Phantasms":
        target="Transmute"
        cost="1 U U"
        text="搜寻一张法术力值为3的牌，展示并置于手上，然后洗牌。"
    elif name=="Fleshwrither":
        target="Transfigure"
        cost="1 B B"
        text="牺牲此生物，搜寻一张法术力值为4的生物牌放进战场，然后洗牌。"
    elif name=="Sojourner's Companion":
        target="ArtifactCycle"
        cost="2"
        text="搜寻一张神器地牌，展示并置于手上，然后洗牌。"
    elif name=="Arctic Merfolk":
        target="Kicker"
        cost="Return<1/Creature>"
        text="增幅，将你操控的一个生物移回其拥有者手上。"
    elif name=="Geosurge":
        target="Restricted"
        text="加七点红色法术力，只能用于施放神器或生物咒语。"
    elif name=="Culling the Weak":
        target="Ritual"
        text="牺牲一个生物，加四点黑色法术力。"
    elif 'Assist' in keys:
        target="Assist"
        text="协力，另一位牌手可支付此咒语的部分或全部通用法术力费用。"
    elif any(k.startswith('Ninjutsu:') for k in keys):
        target="Ninjutsu"
        cost=next(k.split(':')[1] for k in keys if k.startswith('Ninjutsu:'))
        text="忍术，将一个未受阻挡的攻击生物移回手上。将此牌横置且正进行攻击地放进战场。"
    elif any(k.startswith('Reinforce:') for k in keys) and name!="Bannerhide Krushok":
        target="Reinforce"
        _,count,cost=next(k.split(':') for k in keys if k.startswith('Reinforce:'))
        text=f"弃掉此牌，在目标生物上放{count}个+1/+1指示物。"
    else:return
    creature="Creature" in lines[2][6:].split()
    cases=["catalog_modular::event_and_effects"]
    if target=="ArtifactCycle":cases.extend(["catalog_cycling::pay_discard_respond_draw_or_search","catalog_affinity::count_only_matching_permanents_and_preserve_colors"])
    if target in ("Restricted","Ritual"):cases.append("catalog_spells::cast_and_resolve_every_fixed_spell")
    if creature:cases.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    return dict(kind="Modular",event="branches103",target=target,keys=keys,cost=cost,ops=[[target,0,0]],
                trigger=text,auto=[],creature=creature,requires=sorted(cases),lines=lines[1:4])
