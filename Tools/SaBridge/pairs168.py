"""Pinned combination checks. No unreviewed card may use a matching keyword alone."""
from pathlib import Path
import hashlib
import json
import re

from pairs167 import SUITES

CASES = json.loads(Path(__file__).with_suffix(".json").read_bytes())
LABELS = {"Cascade":"倾曳","Madness":"疯魔","Morph":"变身","Squad":"小队","Assist":"协助","Suspend":"延缓",
          "Ripple":"涟波","Dredge":"发掘","Ninjutsu":"忍术","Mobilize":"动员","Soulshift":"转生","Crew":"搭载",
          "Prowess":"灵技","Ward":"守护","Wither":"干枯","Exalted":"颂威","Battle cry":"战嚎","Myriad":"繁影",
          "Mentor":"训导","Enlist":"征列","Blitz":"急袭","Unearth":"破坟","Devour":"吞噬","Outlast":"延生",
          "Flashback":"返照","Changeling":"化形","TypeCycling":"循环","Cycling":"循环","Infect":"侵染",
          "Afflict":"折磨","Modular":"套件","Convoke":"召集","Affinity":"共鸣","Riot":"起事","Fabricate":"装配"}
TOKENS={
 "w_1_1_soldier":("士兵",1,""), "c_1_1_a_thopter_flying":("振翼机",0,"飞行"),
 "c_2_2_shapeshifter_changeling":("变形兽",0,"化形"),"c_a_treasure_sac":("珍宝",0,""),
 "b_2_2_zombie":("灵俑",4,""),"w_1_1_bird_flying":("鸟",1,"飞行"),
 "b_0_1_wizard_noncreature_ping":("法术师",4,"每当你施放非生物咒语时，此衍生物对每位对手各造成1点伤害。")
}


def profile(script):
    name=script.partition("\n")[0].removeprefix("Name:")
    if name not in CASES:
        return
    from modular import localized
    sha,index=CASES[name]
    if hashlib.sha256(script.encode()).hexdigest()!=sha:
        raise ValueError("Changed combination " + name)
    ls=script.splitlines()
    body="Creature" in ls[2].split(":",1)[1].split()
    keys=[l[2:] for l in ls if l.startswith("K:")]
    ids=[k.split(":")[0] for k in keys]
    key=next((k for k in keys if k.split(":")[0] not in ("Flying","Trample","Flash","Reach","Vigilance","Lifelink","First Strike","Deathtouch","Menace","Enchant")),keys[0])
    tag=key.split(":")[0]
    text=localized()[name].replace(r"\n","\n").strip()
    if not re.search("[一-龥]",text):raise ValueError(name)
    parts=text.splitlines()
    messages={}
    for k in ids:
        for line in parts:
            if k in LABELS and LABELS[k] in line:
                messages[k.upper().replace(" ","_")]=line
                break
    trigger=next((l for l in parts if re.search("当|每逢|开始时",re.split(r"[（(]",l)[0])),max(parts,key=len))
    cost=re.search(r"^A:AB\$ .*?Cost\$ ([^|]+)",script,re.M)
    if cost:
        trigger=next((l for l in parts if "：" in re.split(r"[（(]",l)[0]),trigger)
    if tag=="Crew": ops=[["Crew",int(key.split(":")[1]),0],["Fixture",index,0]]
    else:ops=[["Fixture",index,0]]
    spec=dict(kind="Modular",event="pairs168",target=tag,ops=ops,keys=keys,creature=body,
              trigger=trigger,triggerTexts=messages,lines=ls[1:4 if body else 3],
              requires=sorted({"catalog_modular::event_and_effects"} |
                              {SUITES[k] for k in ids if k in SUITES} |
                              ({"catalog_lifecycle::keyword_windows"} if tag in ("Madness","Mentor","Ward","Suspend") else set())))
    if cost:spec["cost"]=cost[1].strip()
    elif ":" in key:spec["cost"]=key.split(":")[-1]
    if tag in ("Morph", "Suspend"):
        spec["cost"]=key.split(":")[-1]
    if tag=="Suspend":
        spec["ops"].insert(0,["Suspend",int(key.split(":")[1]),0])
    if tag=="Devour":
        spec["ops"].insert(0,["Devour",int(key.split(":")[1]),0])
    if 61<=index<=107:
        spec["trigger"]=text
    if "Enchant" in ids:
        spec["trigger"]="结附于生物。"+trigger
        spec["good"]=True
    return spec
