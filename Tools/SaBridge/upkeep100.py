"""Non-mana upkeep costs with independent decline, payment and age checks."""
import hashlib
from complex_mana import SCOPE

COST={
    'Aboroth':'在此生物上放一个-1/-1指示物',
    'Braid of Fire':'加{R}',
    'Gallowbraid':'支付1点生命',
    'Morinfen':'支付1点生命',
    'Phyrexian Soulgorger':'牺牲一个生物',
    'Sheltering Ancient':'在对手操控的一个生物上放一个+1/+1指示物',
    'Wall of Shards':'对手获得1点生命',
    'Deepcavern Imp':'弃一张牌',
    'Rakdos Headliner':'弃一张牌',
    'Skizzik Surger':'牺牲两个地',
    'Ronom Hulk':'支付{1}',
    'Volunteer Reserves':'支付{1}',
    'Jötun Grunt':'将同一坟墓场中的两张牌置于其拥有者的牌库底',
}
PROTECTION={'Enemy of the Guildpact','Guardian of the Guildpact','Mistmeadow Skulk','Kitsune Riftwalker'}

def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in SCOPE or hashlib.sha256(script.encode()).hexdigest()!=SCOPE[name]:
        return
    keys=[s[2:] for s in lines if s.startswith("K:")]
    extra=next((s for s in keys if s.startswith("AlternateAdditionalCost:")),None)
    if extra and name not in {"Titania, Rugged Rumbler","Lys Alana Dignitary"}:
        _,choice,mana=extra.split(':')
        if choice.startswith("Reveal"):
            target='Reveal'
            tribe={"Pirate":"海盗","Elemental":"元素","Kithkin":"洁英","Vampire":"吸血鬼","Goblin":"鬼怪","Elf":"妖精"}[choice.split('/')[1][:-1]]
            text="展示一张"+tribe+"牌"
        elif choice.startswith("Sac"):
            target='Sacrifice'
            text="牺牲一个生物"
        else:
            assert name=="Soaring Stoneglider"
            target='Exile'
            text="从坟墓场放逐两张牌"
            mana=choice
        required=["catalog_modular::event_and_effects","catalog_combat::every_admitted_creature_attacks_and_checks_evasion"]
        if 'Fear' in keys:required.append("catalog_evasion::color_artifact_and_horsemanship_are_independent_checks")
        if 'Menace' in keys:required.append("catalog_menace::menace_requires_a_group_or_no_block")
        return dict(kind="Modular",event="extra_payment",target=target,keys=keys,cost=mana,ops=[],trigger=text,
                    auto=[],creature=True,requires=sorted(required),lines=lines[1:4])
    if name in PROTECTION:
        target='Quality'
        trigger=''
    elif name in COST:
        target="Echo" if any(k.startswith('Echo:') for k in keys) else "Cumulative"
        trigger=('回响' if target=="Echo" else '累积维持')+'—'+COST[name]+'。'
    else:return
    creature='Creature' in lines[2].split(':')[1].split()
    requires=['catalog_modular::event_and_effects']
    if 'Banding' in keys:requires.append("catalog_lifecycle::keyword_windows")
    if 'Legendary' in lines[2]:requires.append("catalog_legend::keep_one_same_name_per_controller")
    if creature:requires.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    return dict(kind="Modular",event="upkeep_cost",target=target,keys=keys,cost=COST.get(name,""),ops=[],
                trigger=trigger,auto=[],creature=creature,requires=sorted(requires),lines=lines[1:4])
