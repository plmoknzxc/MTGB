"""Additional interactions on the remaining non-draft scripts."""
from hashlib import sha256
from complex_mana import SCOPE
TAGS={
"Dwarven Forge-Chanter":("Ward","PayLife<2>","直到回合结束，此生物得+1/+1。"),
"Bannerhide Krushok":("Reinforce","1 G","弃掉此牌，在目标生物上放两个+1/+1指示物。"),
"Wojek Bodyguard":("Mentor","","在目标力量小于此生物的攻击生物上放一个+1/+1指示物。"),
"Ogre Enforcer":("SingleDamage","",""),
"Pili-Pala":("Untap","untap",""),
"Treasonous Ogre":("Dethrone","life","若此生物攻击的牌手生命最多或并列最多，在此生物上放一个+1/+1指示物。"),
"Arcane Signet":("Identity","identity",""),
"Goblin Clearcutter":("Lumber","sac",""),
"Orcish Lumberjack":("Lumber","sac",""),
"Birchlore Rangers":("Morph","G",""),
}
def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in TAGS or sha256(script.encode()).hexdigest()!=SCOPE[name]:return
    target,cost,text=TAGS[name]
    keys=[s[2:] for s in lines if s.startswith("K:")]
    creature="Creature" in lines[2][6:].split()
    cases=["catalog_modular::event_and_effects"]
    if creature:cases.append("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
    if target=="Lumber":cases.append("catalog_sacrifice::choose_one_permanent_and_pay_before_resolution")
    if target=="Ward":cases.append("catalog_trigger_boost::printed_trigger_and_cleanup")
    if target in ("Ward","Mentor"):cases.append("catalog_lifecycle::keyword_windows")
    if target=="Reinforce":cases.append("catalog_combat::graveyard_abilities")
    if target=="Dethrone":cases.append("catalog_combat::combat_keyword_triggers")
    out={"Untap":"*","Dethrone":"R","Lumber":"R/G","Morph":"*"}.get(target,target)
    labels={"Untap":"{2}，重置此生物","Dethrone":"支付3点生命","Lumber":"{T}，牺牲一个树林","Morph":"横置两个未横置的妖精"}
    return dict(kind="Modular",event="more_actions",target=target,keys=keys,cost=cost,ops=[[out,0,0]],
                trigger=text,triggerTexts={"0":labels[target]} if target in labels else {"WARD":"守护，支付2点生命。"} if target=="Ward" else {},
                auto=[],creature=creature,requires=sorted(cases),lines=lines[1:4])
