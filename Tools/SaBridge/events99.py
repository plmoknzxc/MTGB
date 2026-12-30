"""Pinned nonland fixtures. Keep simultaneous triggers and alternate costs explicit."""
import hashlib
from complex_mana import SCOPE

LABELS={
    "Cascade":"倾曳，放逐牌库顶的牌，直到放逐一张法术力值较小的非地牌。你可以免费施放该牌。",
    "Champion":"夺冠，将另一个符合条件的永久物放逐，否则牺牲此牌。此牌离场时，将放逐的牌移回战场。",
    "Enlist":"征召，结算时将所横置生物的力量加到此生物的力量上，直到回合结束。",
    "Provoke":"挑衅，选择对手的一个生物，你可以重置它，使其本回合若能阻挡此生物便须阻挡。",
    "Amplify":"增援，此生物进战场时，可以展示与其有相同生物类别的手牌来增加+1/+1指示物。",
    "Double team":"双打，攻击时将一张此牌的复制品变到手上，两者永久失去双打。",
}
OMIT={"Bloodbraid Challenger","Ardent Plea","Feral Throwback"}

def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name in OMIT or name not in SCOPE or hashlib.sha256(script.encode()).hexdigest()!=SCOPE[name]:
        return
    keys=[s[2:] for s in lines if s.startswith("K:")]
    target=next((k.split(':')[0] for k in keys if k.split(':')[0] in LABELS),None)
    if not target:return
    requires=["catalog_modular::event_and_effects","catalog_combat::every_admitted_creature_attacks_and_checks_evasion"]
    for key,case in [("Changeling","catalog_changeling::creature_types_across_zones_and_controllers"),
                     ("Affinity:Artifact","catalog_affinity::count_only_matching_permanents_and_preserve_colors"),
                     ("Menace","catalog_menace::menace_requires_a_group_or_no_block")]:
        if key in keys:requires.append(case)
    return dict(kind="Modular",event="keyword_choice",target=target,keys=keys,cost="",ops=[],
                trigger=LABELS[target],triggerTexts={"WARD":"守护，除非该咒语或异能的操控者支付{2}，否则反击之。"} if target=="Enlist" and "Ward:2" in keys else {},auto=[],creature=True,requires=sorted(requires),lines=lines[1:4])
