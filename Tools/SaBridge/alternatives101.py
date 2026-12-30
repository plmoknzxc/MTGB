"""Match only the audited choice and timing variants in the frozen 213."""
import hashlib
from complex_mana import SCOPE

MODES={'Foretell':'预示','Plot':'预谋','Warp':'跃迁','Spectacle':'揭幕','Surge':'潮涌','Morph':'变身','Disguise':'伪装'}
def profile(script):
    lines=script.strip().splitlines()
    name=lines[0][5:]
    if name not in SCOPE or hashlib.sha256(script.encode()).hexdigest()!=SCOPE[name]:
        return
    keys=[s[2:] for s in lines if s.startswith("K:")]
    if name in {"Mox Tantalite","Rift Sower","Sol Talisman","Lotus Bloom","Workhorse","Pentad Prism","Morselhoarder","Zagoth Crystal"}:
        suspend=next((k for k in keys if k.startswith("Suspend:")),None)
        cases=['catalog_modular::event_and_effects']
        creature="Creature" in lines[2].split(':')[1].split()
        if creature:cases.append('catalog_combat::every_admitted_creature_attacks_and_checks_evasion')
        if name=="Morselhoarder":cases.append("catalog_hybrid::all_hybrid_payments_and_color_boundaries")
        if name=="Zagoth Crystal":cases.append("catalog_cycling::pay_discard_respond_draw_or_search")
        if suspend:cases.append("catalog_lifecycle::keyword_windows")
        count,cost=suspend.split(':')[1:] if suspend else ("0","")
        text={"Workhorse":"移去一个+1/+1指示物","Pentad Prism":"移去一个充电指示物","Morselhoarder":"移去一个-1/-1指示物",
              "Lotus Bloom":"{T}，牺牲此牌"}.get(name,"{T}")
        out={"Workhorse":"C","Sol Talisman":"CC","Zagoth Crystal":"B/G/U"}.get(name,"*")
        return dict(kind='Modular',event='timed_mana',target="Suspend" if suspend else "CounterMana",keys=keys,cost=cost,
                    ops=[[out,int(count),0]],trigger="延缓：移去一个计时指示物。" if suspend else "",triggerTexts={"0":text},
                    auto=[],creature=creature,requires=sorted(cases),lines=lines[1:4])
    kw=next((k for k in keys if k.partition(':')[0] in MODES),None)
    if not kw or name=='Birchlore Rangers':return
    key,_,cost=kw.partition(':')
    target="Morph" if key=="Disguise" else key
    trigger={"Warp":"在结束步骤开始时，放逐此生物。以后的回合中，你可以从放逐区施放它。",
             "Foretell":"预示：支付{2}，将此牌面朝下放逐，以后的回合可支付预示费用施放。",
             "Plot":"预谋：放逐此牌。以后的回合中，你可以于法术时机免费施放它。"}.get(key,'')
    cases=['catalog_modular::event_and_effects','catalog_combat::every_admitted_creature_attacks_and_checks_evasion']
    if 'Menace' in keys:cases.append('catalog_menace::menace_requires_a_group_or_no_block')
    return dict(kind='Modular',event='cast_timing',target=target,keys=keys,cost=cost,ops=[[key,0,0]],trigger=trigger,
                auto=[],creature=True,requires=sorted(cases),lines=lines[1:4])
