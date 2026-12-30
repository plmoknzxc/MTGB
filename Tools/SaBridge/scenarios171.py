"""Compile reviewed outcomes for independent native and two-seat replays."""
import hashlib
import os
import json
from pathlib import Path
import re

CASES=json.loads(Path(__file__).with_suffix(".json").read_bytes())
for batch in (172,173,174,175,176,177,178,179,180,181):
    additions=json.loads(Path(__file__).with_name(f"scenarios{batch}.json").read_bytes())
    if batch == 181:
        SCALE_CASES=frozenset(additions)
    if batch == 178:
        VARIANT_CASES = frozenset(n for n, (_, paths) in additions.items()
                                  if paths and paths[0].startswith(("mode0:", "mode1:", "buy:", "jump:", "retrace:")))
    if batch == 175:
        SCRY_CASES = frozenset(additions)
    if CASES.keys() & additions.keys():
        raise ValueError("Reviewed paths cannot overwrite an earlier batch")
    CASES.update(additions)
COMPONENT_CASES = json.loads(Path(__file__).with_name("components182.json").read_bytes())
additions=json.loads(Path(__file__).with_name("components183.json").read_bytes())
if COMPONENT_CASES.keys() & additions.keys():
    raise ValueError("Component batches overlap")
COMPONENT_CASES.update(additions)
# Diagnostic cohorts are opt-in. Never discover or install an arbitrary latest file.
if os.environ.get("MTGB_SA_PROGRAM_PREVIEW"):
    preview=json.loads(Path(os.environ["MTGB_SA_PROGRAM_PREVIEW"]).read_bytes())
    if COMPONENT_CASES.keys() & preview.keys():
        raise ValueError("Preview shadows existing coverage")
    COMPONENT_CASES.update(preview)
if CASES.keys() & COMPONENT_CASES.keys():
    raise ValueError("Component cases cannot overwrite reviewed profiles")
CASES.update({n: entry[:2] for n, entry in COMPONENT_CASES.items()})
TOKEN_TEMPLATES=json.loads(Path(__file__).with_name("scenario_tokens173.json").read_bytes())

TOKEN_TEMPLATES.update({
    "g_1_1_squirrel": ["Chatter of the Squirrel", "Squirrel Token"],
    "u_2_2_djinn_monk_flying": ["Skywise Teachings", "Djinn Monk Token"],
    "w_1_1_kithkin_soldier": ["Militia's Pride", "Kithkin Soldier Token"],
    "g_3_3_elephant": ["Call of the Herd", "Elephant Token"],
    "wb_1_1_inkling_flying": ["Eternal Student", "Inkling Token"],
    "rw_3_2_spirit": ["Illustrious Historian", "Spirit Token"],
    "w_1_1_warrior_vigilance": ["Steward of Solidarity", "Warrior Token"],
})


def profile(script):
    name=script.splitlines()[0].removeprefix("Name:")
    if name not in CASES:
        return
    return _profile(script, CASES[name], COMPONENT_CASES.get(name))


def preview_component(script, entry):
    """Compile a proposed component with the exact release checks, without registering it."""
    name=script.splitlines()[0].removeprefix("Name:")
    if name in CASES:
        raise ValueError("Preview shadows registered card: "+name)
    return _profile(script,entry[:2],entry)


def _profile(script, pair, component):
    name=script.splitlines()[0].removeprefix("Name:")
    sha,paths=pair
    if hashlib.sha256(script.encode()).hexdigest()!=sha:
        raise ValueError("Stale action paths: "+name)
    if not paths:
        raise ValueError("Missing action path: "+name)
    if component is not None:
        from component_lab import reviewed
        if reviewed(script, component[2]) != paths:
            raise ValueError("Changed effect chain: "+name)
    if paths[0].startswith("qty:"):
        if name in SCALE_CASES:
            from scale_paths import propose
        else:
            from quantity_plan import propose
        if propose(script) != paths:
            raise ValueError("Changed amount or selector: "+name)
    if paths[0].startswith(("storm:", "rebound:")):
        from transition_paths import propose
        if propose(script) != paths:
            raise ValueError("Incomplete storm or rebound path: " + name)
    if name in VARIANT_CASES:
        from variant_paths import propose
        if propose(script) != paths:
            raise ValueError("Incomplete cast variants: "+name)
    if name in SCRY_CASES and paths[0].startswith("sp:") and len(script.splitlines())==6:
        from scry_paths import spell_path
        generated = spell_path(script)
        if not generated or paths != [generated]:
            raise ValueError("Changed scry path: "+name)
    from modular import localized
    text=localized()[name].replace(r"\n","\n").strip()
    if not re.search("[一-龥]",text):
        raise ValueError("Missing text: "+name)
    if name in VARIANT_CASES and paths[0].startswith("mode0:"):
        labels = [line.strip()[1:].strip() for line in text.splitlines() if line.strip().startswith("•")]
        if len(labels) != 2 or not all(re.search("[一-龥]", label) for label in labels):
            raise ValueError("Missing localized modes: "+name)
    ls=script.splitlines()
    keys=[s[2:] for s in ls if s.startswith("K:")]
    acts=[s for s in ls if s.startswith("A:AB$")]
    costs=[s.partition("Cost$ ")[2].partition(" |")[0] for s in acts]
    labels=[l for l in text.splitlines() if "：" in l]
    if len(acts)==2 and len(labels)==1 and "或" in labels[0]:
        left,right=labels[0].split("：",1)
        labels=[v+"："+right for v in left.split("或")]
    # A generated sequence has one identity, but one checked step per root.
    # reviewed() above reparses the pinned script and validates the entire sequence.
    program=component[2]["plan"].get("program") if component is not None else None
    checked=([p for p in program if not p.get("plain")] if program else [])
    count=sum(p.get("activation",False) for p in checked) if program else sum(
        path.startswith(("a:","mana:")) for path in paths)
    if not paths or len(acts)!=count or (acts and len(acts)!=len(labels)):
        raise ValueError("Incomplete abilities: "+name)
    if (len(checked) if program else len(paths))<len(acts)+sum(l.startswith(("T:","A:SP$")) for l in ls):
        raise ValueError("Missing event: "+name)
    mana=[i for i,a in enumerate(acts) if a.startswith("A:AB$ Mana ")]
    if len(mana)!=sum(v.startswith("mana:") for v in paths):
        raise ValueError("Missing mana branch: "+name)
    if mana:
        costs=[v for i,v in enumerate(costs) if i not in mana]
        labels=[v for i,v in enumerate(labels) if i not in mana]
    body="Creature" in ls[2].split(":")[1].split()
    extra={}
    if mana:
        extra["entersTapped"]="enters tapped" in script.partition("Oracle:")[2]
    tokens=set(re.findall(r"TokenScript\$ (\w+)",script))
    expected=set(re.findall(r"tk\d+\.(\w+)",",".join(paths)))
    if component is not None:
        expected={op["token"] for op in component[2]["plan"]["ops"] if op["op"]=="Token"}
    if tokens!=expected or len(tokens)>1:
        raise ValueError("Unverified token path: "+name)
    if tokens:
        key,=tokens
        extra["tokenTemplate"],extra["tokenName"]=TOKEN_TEMPLATES[key]
    prompts = {str(i):v for i,v in enumerate(labels) if acts}
    if component is not None:
        payment=component[2]["plan"].get("payment")
        if payment:
            from component_lab import EITHER
            prompts["AdditionalCost"] = {
                "Discard<1/Card>":"弃一张牌", "Discard<1/Land>":"弃一张地牌",
                "Sac<1/Creature>":"牺牲一个生物", "Sac<1/Artifact>":"牺牲一个神器",
                "Sac<1/Permanent>":"牺牲一个永久物", "Sac<1/Land>":"牺牲一块地",
                EITHER:"牺牲一个神器或生物"
            }[payment]
    return dict(**extra,kind="Modular",event="scenarios171",target="reviewed",keys=keys,creature=body,
                trigger=text,triggerTexts=prompts,
                lines=ls[1:4 if body else 3],ops=[["Paths",len(paths),len(acts)]],
                paths=paths,costs=costs,requires=["catalog_modular::event_and_effects"])
