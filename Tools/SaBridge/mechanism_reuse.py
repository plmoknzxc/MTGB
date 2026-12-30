"""Compose verified creature fixtures. Every rule must have a consumer.

The original script is always played. Reducing the script to one ability
is only for deriving parameters from an existing recognizer.
"""
import re
from collections import Counter

import batch76, batch79, batch83
from auto_family import TRIGGERS, NUMBERED
from evasion import COLOR_PROTECTION

AUTO = {"Exalted","Bushido","Flanking","Infect","Wither","Toxic","Indestructible","Shadow","Persist","Undying","Renown","Evolve","Rampage"}
STATIC = batch76.BASIC | {"Flash","Defender","Fear","Hexproof","Shroud","Prowess"}
COMBAT_TRIGGERS = {
    "Battle cry": "直到回合结束，其他每个攻击生物各得+1/+0。",
    "Training": "见习：在此生物上放置一个+1/+1指示物。",
    "Dethrone": "义勇：在此生物上放置一个+1/+1指示物。",
    "Melee": "乱斗：本次战斗中每有一位受你攻击的对手，此生物便得+1/+1直到回合结束。",
    "Afflict": "折磨：防御牌手失去{n}点生命。",
}
BLOCK_REQUIREMENTS = {
    "CARDNAME must be blocked if able.":("one","This creature must be blocked if able."),
    "All creatures able to block CARDNAME do so.":("all","All creatures able to block this creature do so."),
    "MustBeBlockedByAll:Creature.withFlying":("flyers","All creatures with flying able to block this creature do so."),
}
TYPES = {"Artifact":"artifacts", "Vampire":"Vampires", "Zombie":"Zombies", "Werewolf":"Werewolves",
         "Goblin":"Goblins", "Elf":"Elves", "Cleric":"Clerics", "Beast":"Beasts"}
CASES = {
    "combat":"catalog_combat::every_admitted_creature_attacks_and_checks_evasion",
    "effects":"catalog_modular::event_and_effects",
    "auto":"catalog_auto::paired_keyword_effects",
    "colour":"catalog_protection::colour_protection",
    "hybrid":"catalog_hybrid::all_hybrid_payments_and_color_boundaries",
    "flash":"catalog_static::flash_only_with_priority_and_enough_mana",
    "targeting":"catalog_evasion::targeted_spells_respect_controller_and_reject_forged_targets",
    "fear":"catalog_evasion::color_artifact_and_horsemanship_are_independent_checks",
    "prowess":"catalog_trigger_boost::printed_trigger_and_cleanup",
    "phyrexian":"catalog_hybrid::phyrexian_mana_and_life_boundaries",
    "blocking":"catalog_combat::mandatory_block_declarations",
    "combat_trigger":"catalog_combat::combat_keyword_triggers",
    "grave":"catalog_combat::graveyard_abilities",
    "lifecycle":"catalog_lifecycle::keyword_windows",
    "entry":"catalog_entry_counters::entry_choices",
    "tap_payment":"catalog_convoke::each_assisted_spell_pays_once",
}


def words(text):
    # Keep all non-reminder text. Never split commas inside mana choices.
    return re.sub(r"\s+\([^()]*\)", "", text).strip()


def profile(script):
    return analyse(script)[0]


def exact_action(spec, core, mana, text):
    """One action must own the whole paragraph, not just a matching suffix."""
    if not mana:
        if spec["target"]=="Fabricate":
            return True  # batch83 checked the entire sentence, including token identity.
        label,_,value=core.partition(":")
        if spec["cost"]:
            value="".join("{"+s+"}" for s in spec["cost"].split())
        return words(text)==(label+" "+value).strip()
    if len(mana)!=1 or spec.get("combo"):
        return bool(spec.get("combo"))
    prices=[]
    for unit in spec["cost"].split():
        if unit=="Sac<1/CARDNAME>":
            prices.append("Sacrifice this creature")
        elif unit.startswith("PayLife<"):
            prices.append("Pay "+unit[8:-1]+" life")
        elif unit=="T":
            prices.append("{T}")
        elif unit.isdigit() or unit in "WUBRG":
            if not prices:
                prices.append("")
            prices[0]+="{"+unit+"}"
        else:
            return False
    return text==", ".join(prices)+": "+mana[0].split(" | SpellDescription$ ")[-1]


def triggered(core, text, lines):
    name,_,arg=core.partition(":")
    if name not in ("Soulshift","Afterlife","Extort"):
        return None
    n=int(arg or 1)
    if name=="Soulshift":
        reminder=f"When this creature dies, you may return target Spirit card with mana value {n} or less from your graveyard to your hand."
        trigger=f"转生{n}：你可以将目标法术力值不大于{n}的精怪牌从你的坟墓场移回你手上。"
    elif name=="Afterlife":
        reminder="When this creature dies, create "+("a" if n==1 else "two")+" 1/1 white and black Spirit creature token"+("s" if n>1 else "")+" with flying."
        trigger=f"往生{n}：派出{n}个具飞行异能的1/1白黑双色精怪衍生生物。"
    else:
        reminder="Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain that much life."
        trigger="敲诈：你可以支付{W/B}。若如此作，每位对手失去1点生命，你获得等量的生命。"
    if text!=core.replace(":"," ")+" ("+reminder+")":
        return None
    return dict(kind="Modular",event="nonland",target=name,cost="",trigger=trigger,
                creature=True,ops=[[name,n,0]],lines=lines[1:4])


def analyse(script):
    from composition import plan
    from lifecycle import profile
    from entry import profile as entry_profile
    extra=profile(script,CASES) or entry_profile(script,CASES)
    if extra:
        return extra,""
    return plan(script, _recognize, CASES)


def _recognize(script):
    lines=script.strip().splitlines()
    if (len(lines)<6 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"Types:(?:Legendary )?(?:Artifact |Enchantment )?Creature [\w -]+",lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*",lines[3])):
        return None,"不属于固定身材生物"
    phy=re.fullmatch(r"ManaCost:[1-9] ([WUBRG])P(?: \1P)?",lines[1])
    if not phy and not re.fullmatch(r"ManaCost:(?:[1-9] )?[WUBRG]{1,2}(?: [WUBRG]{1,2})*|ManaCost:[1-9]",lines[1]):
        return None,"尚未适配施放费用"
    hybrid=[s for s in lines[1][9:].split() if len(s)==2 and not s.endswith("P")]
    if any(s[0]==s[1] for s in hybrid) or len(hybrid)>5:
        return None,"混血费用需专项验证"
    required={"combat","effects"}
    if hybrid:
        required.add("hybrid")
    keys=[]; printed=[]; auto=[]; types=[]; cores=[]; mana=[]; triggers={}
    for line in lines[4:-1]:
        if line.startswith("A:AB$ Mana |"):
            mana.append(line)
            continue
        if not line.startswith("K:"):
            return None,"尚无验证器 "+line.split("|")[0]
        k=line[2:]
        if k in keys and k!="Prowess":
            return None,"重复异能 "+k
        keys.append(k)
        kind,sep,param=k.partition(":")
        if kind in AUTO and (bool(re.fullmatch("[1-9]",param)) if kind in NUMBERED else not sep):
            auto.append(kind)
            required.add("auto")
            if kind in TRIGGERS:
                if kind.upper() in triggers:
                    return None,"同名触发参数需单独区分 "+kind
                triggers[kind.upper()]=TRIGGERS[kind].format(n=param)
        elif kind in ("Scavenge","Unearth") and re.fullmatch(r"(?:[0-9]|[WUBRG])(?: [WUBRG])*",param):
            required.add("grave")
            printed.append(kind+" "+"".join("{"+s+"}" for s in param.split()))
            continue
        elif k=="Landwalk:Swamp" and any(l.startswith("K:Scavenge:") for l in lines):
            printed.append("Swampwalk")
            continue
        elif k=="Cycling:2" and any(l.startswith("K:Unearth:") for l in lines):
            printed.append("Cycling {2}")
            continue
        elif k=="CARDNAME can't block." and any(l.startswith("K:Unearth:") for l in lines):
            printed.append("This creature can't block.")
            continue
        elif kind in COMBAT_TRIGGERS:
            if not (re.fullmatch(r"Afflict:[1-9]",k) if kind=="Afflict" else not sep):
                return None,"战斗触发参数未覆盖 "+k
            triggers[kind.upper().replace(" ","_")]=COMBAT_TRIGGERS[kind].format(n=param)
            required.add("combat_trigger")
        elif k in BLOCK_REQUIREMENTS:
            required.add("blocking")
            printed.append(BLOCK_REQUIREMENTS[k][1])
            continue
        elif k in STATIC:
            if k=="Flash":
                required.add("flash")
            if k in ("Shroud","Hexproof"):
                required.add("targeting")
            if k=="Fear":
                required.add("fear")
            if k=="Prowess":
                required.add("prowess")
                triggers["PROWESS"]="直到回合结束，此生物得+1/+1。"
        elif k in COLOR_PROTECTION:
            required.add("colour")
        elif kind=="Protection":
            selector,_,label=param.partition(":")
            item=selector.split(".")[-1]
            if (item not in TYPES or selector not in {item,"Card."+item,"Creature."+item}
                    or label.removeprefix("Protection from ")!=TYPES[item]):
                return None,"保护范围需验证 "+selector
            types.append(item)
            printed.append("Protection from "+TYPES[item])
            continue
        elif re.fullmatch(r"(?:Morph|Megamorph|Echo):(?:[1-9]|[WUBRG])(?: [WUBRG])*|Bloodthirst:[1-9]|Unleash|Riot|Fabricate:[12]|Afterlife:[12]|Soulshift:[1-9]|Extort",k):
            cores.append(k)
            continue
        else:
            return None,"未覆盖关键词 "+k
        printed.append(k.replace(":"," "))
    if len(cores)+bool(mana)>1:
        return None,"多个独立操作需拆分验证"
    if "Shadow" in keys and (types or "Flying" in keys):
        return None,"攻防限制需要专门的合法组合"
    # Consume the oracle paragraph belonging to the parameterized action,
    # then require an exact multiset match for all remaining keyword text.
    parts=lines[-1][7:].split(r"\n")
    blocks=[BLOCK_REQUIREMENTS[k] for k in keys if k in BLOCK_REQUIREMENTS]
    combat=[k for k in keys if k.split(":")[0] in COMBAT_TRIGGERS]
    if combat:
        others=set(keys)-set(combat)
        allowed={"Flying","Reach","Menace","Trample","First Strike","Double Strike","Hexproof","Vigilance","Haste"}
        if combat[0].startswith("Afflict:"):
            allowed={"Flying","Reach","Prowess","Vigilance","Haste"}
        if len(combat)!=1 or mana or hybrid or phy or not others <= allowed:
            return None,"战斗触发与其它操作需联合验证"
    if blocks and (len(blocks)!=1 or mana or hybrid or
                   {k for k in keys if k not in BLOCK_REQUIREMENTS and k not in {"Haste","Deathtouch","Wither"} and not k.startswith("Scavenge:")} or
                   parts.count(blocks[0][1])!=1):
        return None,"阻挡要求与其它异能需联合验证"
    if phy:
        color=phy[1]
        if parts[0]!=f"({{{color}/P}} can be paid with either {{{color}}} or 2 life.)":
            return None,"非瑞克西亚法术力牌文不符"
        if mana or cores or auto or types or not set(keys)<=batch76.BASIC:
            return None,"支付生命与其它操作需联合验证"
        parts.pop(0)
        required.add("phyrexian")
    if hybrid and len(set(hybrid))==1:
        a,b=hybrid[0]
        if parts[0]=="({%s/%s} can be paid with either {%s} or {%s}.)"%(a,b,a,b):
            parts.pop(0)
    base=lines[:4]
    spec=dict(kind="Modular",event="nonland",target="Abilities",cost="",trigger="",
              creature=True,ops=[],lines=lines[1:4])
    if "grave" in required:
        grave=[k for k in keys if k.startswith(("Scavenge:", "Unearth:"))]
        other=set(keys)-set(grave)
        if len(grave)!=1 or mana or (not other<=batch76.BASIC and other not in (
                {"Landwalk:Swamp"},{"Cycling:2"},{"CARDNAME can't block."},{"All creatures able to block CARDNAME do so."})):
            return None,"坟墓场异能组合需联合验证"
        spec["graveAbility"]=grave[0]
        spec["trigger"]=("食腐：在目标生物上放置等同于此牌力量的+1/+1指示物。"
                         if grave[0].startswith("Scavenge:") else
                         "破坟：将此牌从坟墓场移回战场。它获得敏捷。下一个结束步骤开始时或它将离场时，将它放逐。")
    if cores or mana:
        count=len(mana) or 1
        body=mana or ["K:"+cores[0]]
        pos=next((i for i,l in enumerate(parts) if cores and l.startswith(cores[0].split(":")[0])), len(parts)-count)
        if pos<0:
            return None,"异能与牌文段落不符"
        raw=parts[pos:pos+count]
        del parts[pos:pos+count]
        text=r"\n".join(raw)
        # Hybrid payment is checked independently on the original script.
        sample=base.copy()
        if hybrid:
            sample[1]="ManaCost:"+" ".join(s[0] for s in lines[1][9:].split())
        reduced="\n".join(sample+body+["Oracle:"+text])
        spec=triggered(cores[0],text,base) if cores else None
        spec=spec or batch76.profile(reduced) or batch79.profile(reduced) or batch83.profile(reduced)
        if spec:
            spec["lines"]=lines[1:4]
        if mana:
            combo=re.fullmatch(r"A:AB\$ Mana \| Cost\$ T \| Produced\$ Combo ([WUBRG]) ([WUBRG]) ([WUBRG]) \| SpellDescription\$ (.+)",mana[0])
            if len(mana)==1 and combo:
                colors="".join(combo.groups()[:3])
                desc="Add {%s}, {%s}, or {%s}." % tuple(colors)
                if len(set(colors))==3 and combo[4]==desc and text=="{T}: "+desc:
                    spec=dict(kind="Modular",event="nonland",target="Mana",cost="T",trigger="",
                              creature=True,ops=[["Any",1,0]],lines=base[1:],combo=colors)
            if not keys:
                return None,"单独产费需专项验证"
        if not spec or spec["target"] not in {"Mana","Morph","Bloodthirst","Unleash","Riot","Echo","Fabricate","Soulshift","Afterlife","Extort"}:
            return None,"费用或异能参数尚未适配"
        if not exact_action(spec,cores[0] if cores else "",mana,text):
            return None,"费用或异能牌文存在额外条件"
    if not keys:
        return None,"无可复用异能"
    actual=[]
    for paragraph in parts:
        for word in re.split(r",\s*|;\s*| and (?=from )",words(paragraph)):
            word=word.removeprefix("and ")
            actual.append(("Protection "+word if word.startswith("from ") else word).lower())
    if Counter(actual)!=Counter(p.lower() for p in printed):
        return None,"完整牌文与异能清单不一致"
    if keys.count("Prowess")>1:
        spec["prowessCount"]=keys.count("Prowess")
    if phy:
        spec["phyrexian"]=lines[1].count(color+"P")
    if blocks:
        spec["blockRequirement"]=blocks[0][0]
    if combat:
        spec["combatTrigger"]=combat[0]
        if "Prowess" in keys:
            spec["trigger"]=triggers["PROWESS"]
    if types:
        if spec["target"] not in ("Abilities","Morph") or spec["target"]=="Morph" and "Artifact" in types:
            return None,"保护与该异能的组合需专项验证"
        if spec["target"]=="Abilities":
            spec["target"]="Protection"
        spec["ops"].extend([[item,0,0] for item in types])
    if len(triggers)>1 or triggers and spec["trigger"]:
        spec["triggerTexts"]=triggers
    if triggers and not spec["trigger"]:
        spec["trigger"]=next(iter(triggers.values()))
    spec.update(keys=keys,auto=auto,requires=sorted(CASES[k] for k in required))
    if "Landwalk:Swamp" in keys:
        spec["requires"].append("catalog_evasion::landwalk_uses_defending_players_subtypes")
    if "Cycling:2" in keys:
        spec["requires"].append("catalog_cycling::pay_discard_respond_draw_or_search")
    return spec,""
