"""Combine verified target/effect parsers with bounded homogeneous target lists."""
import re

# Every pair has its own negative/zero/positive checks in the engine fixture.
RANGES = {(0, 2): "up to two", (0, 3): "up to three", (1, 2): "one or two", (2, 2): "two"}
NOUN = {"Creature":"creatures", "Permanent.nonLand":"nonland permanents",
        "Creature,Enchantment":"creatures and/or enchantments", "Artifact":"artifacts",
        "Creature.withoutFlying":"creatures without flying", "Land":"lands",
        "Creature.YouOwn":"creature cards", "Permanent.YouOwn":"permanent cards",
        "Creature.YouCtrl":"creatures you control"}
SCOPE = {
    "Recover":{"Creature.YouOwn","Permanent.YouOwn"},
    "Bounce":{"Creature","Permanent.nonLand","Creature,Enchantment"},
    "Destroy":{"Land","Artifact"}, "Exile":{"Artifact"},
    "Tap":{"Land","Creature","Creature.withoutFlying"},
    "Pump":{"Creature","Creature.YouCtrl"}, "PutCounter":{"Creature"},
    "Flying":{"Creature"},
}


def descriptions(target, bounds, ops):
    q = RANGES[bounds]+" target "+NOUN[target]
    (op, a, b), *tail = ops
    if target not in SCOPE.get(op, ()):
        return set()
    if op == "Recover":
        return {"return "+q+" from your graveyard to your hand."}
    if op == "Bounce":
        return {"return "+q+" to their owners' hands."}
    if op in ("Tap", "Destroy", "Exile"):
        return {op.lower()+" "+q+"."}
    if op == "PutCounter" and a == b == 1:
        out = {"put a +1/+1 counter on each of "+q+"."}
        if bounds == (0,2):
            out.add("support 2.")
        return out
    if op == "Flying" and not tail:
        return {q+" gain flying until end of turn."}
    if op == "Pump" and a >= -1 and b >= -1 and len(tail) <= 1:
        text = q+f" each get {a:+}/{b:+}"
        if tail:
            if tail[0][0] not in ("Flying","First Strike","Lifelink"):
                return set()
            text += " and gain "+tail[0][0].lower()
        return {text+" until end of turn."}
    return set()


def profile(script):
    from modular import fields, localized
    from target_chain import step, normalize
    lines = script.strip().splitlines()
    if (len(lines)!=5 or not lines[0].startswith("Name:") or
        not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*",lines[1]) or
        lines[2] not in ("Types:Instant","Types:Sorcery") or
        not lines[3].startswith("A:SP$ ") or not lines[4].startswith("Oracle:")):
        return
    name = lines[0][5:]
    args = fields(lines[3][2:])
    op = args.pop("SP", "")
    target = args.pop("ValidTgts","")
    lo, hi = args.pop("TargetMin",""), args.pop("TargetMax","")
    if target not in NOUN or lo not in ("0","1","2") or hi not in ("2","3"):
        return
    bounds = int(lo), int(hi)
    if bounds not in RANGES:
        return
    args.pop("TgtPrompt",None)
    description = args.pop("SpellDescription","")
    parsed = step(op, args, target, True, name)
    if not parsed or args:
        return
    ops, _ = parsed
    english = descriptions(target, bounds, ops)
    if normalize(lines[4][7:]) not in english or normalize(description) not in english:
        return
    rule = localized().get(name,"").replace("\\n","")
    if not re.search(r"[\u4e00-\u9fff]",rule) or re.search("[a-zA-Z]{3,}",rule):
        return
    return dict(kind="Modular",event="range_spell",target=target,keys=[],
                ops=[["Range", *bounds], *ops], trigger=rule, lines=lines[1:3], creature=False)
