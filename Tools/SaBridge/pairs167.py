"""Keyword + second ability. The fixture always runs the intact script."""
import hashlib
import json
import re
from pathlib import Path

CASES = json.loads(Path(__file__).with_suffix(".json").read_bytes())
SUITES = {
    **dict.fromkeys("Evolve Undying Persist Flanking Bushido Exalted Shadow Wither Infect Toxic".split(),
                    "catalog_auto::paired_keyword_effects"),
    **dict.fromkeys(["Cycling", "TypeCycling"], "catalog_cycling::pay_discard_respond_draw_or_search"),
    "Landwalk": "catalog_evasion::landwalk_uses_defending_players_subtypes",
    "Prowess": "catalog_trigger_boost::printed_trigger_and_cleanup",
    "Changeling": "catalog_changeling::creature_types_across_zones_and_controllers",
    "Enchant": "catalog_aura::enchant_and_lose_host",
    "Affinity": "catalog_affinity::count_only_matching_permanents_and_preserve_colors",
    **dict.fromkeys(["Convoke","Improvise"], "catalog_convoke::each_assisted_spell_pays_once"),
}
KEYWORDS = {"Echo":"返响", "Bushido":"武士道", "Ward":"守护", "Exalted":"颂威",
            "Afflict":"折磨","Persist":"留存","Undying":"不息","Prowess":"灵技",
            "Flanking":"侧面攻击", "Cumulative upkeep":"累积维持", "Crew":"搭载"}


def profile(script):
    name = script.partition("\n")[0].removeprefix("Name:")
    if name not in CASES:
        return
    from modular import localized
    sha, phase, op, x, y, kw = CASES[name]
    if hashlib.sha256(script.encode()).hexdigest() != sha:
        raise ValueError("Recheck keyword pair " + name)
    ls = script.splitlines()
    keys = [l[2:] for l in ls if l.startswith("K:")]
    ids = [k.split(":")[0] for k in keys]
    body = "Creature" in ls[2].split(":",1)[1].split()
    text = localized()[name].replace(r"\n","\n").strip()
    if not re.search("[一-龥]",text):
        raise ValueError("Missing Chinese text " + name)
    parts = text.splitlines()
    messages = {}
    for tag,label in KEYWORDS.items():
        if tag in ids:
            part = next((s for s in parts if label in s), None)
            if part:
                messages[tag.upper().replace(" ","_")] = part
    core = [p for p in parts if p not in messages.values() and not p.startswith(("循环","基本地循环"))]
    trigger = max(core or parts,key=len)
    if phase == "activate":
        trigger = next((s for s in parts if "：" in re.split(r"[（(]",s)[0]),trigger)
    elif phase != "static":
        trigger = next((s for s in core if re.search(r"当|每逢|开始时",re.split(r"[（(]",s)[0])),trigger)
    cost = re.search(r"A:AB\$ .*?Cost\$ ([^|]+)",script)
    ops = [[op,x,y],[kw,0,0]]
    target = phase
    if "Crew" in ids:
        target = "Crew"
        ops.insert(0,[phase,int(keys[ids.index("Crew")].split(":")[1]),0])
    spec = dict(kind="Modular", event="pairs167", target=target, ops=ops, keys=keys,
                creature=body, trigger=trigger, triggerTexts=messages,
                lines=ls[1:4 if body else 3], requires=sorted({SUITES[tag] for tag in ids if tag in SUITES}))
    if cost:
        spec["cost"] = cost[1].strip()
    if phase=="aura":
        spec["trigger"]="结附于生物。"+trigger
        spec["good"]=True if op=="flame" else x>=0 and y>=0
    return spec
