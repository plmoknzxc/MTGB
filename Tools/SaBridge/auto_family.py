"""Complete printed keyword profiles. No free-form scripts in the admission file."""
import hashlib
import json
import os
from pathlib import Path
import re

from evasion import COMBAT_KEYWORDS

APPROVED = Path(__file__).with_name("approved_keywords.json")
# One source must not represent multiple different triggers in the same UI.
TRIGGERS = {
    "Exalted": "颂威～每当由你操控的生物单独攻击时，它得+1/+1直到回合结束。",
    "Bushido": "武士道 {n}～每当此生物阻挡或被阻挡时，它得+{n}/+{n}直到回合结束。",
    "Flanking": "侧面攻击～不具侧面攻击的生物阻挡此生物时，该阻挡者得-1/-1直到回合结束。",
    "Rampage": "狂暴 {n}～除第一个阻挡者外，每多一个阻挡者，此生物便得+{n}/+{n}直到回合结束。",
    "Renown": "铭勇 {n}～每当此生物对牌手造成战斗伤害时，若它尚未铭勇，在其上放置{n}个+1/+1指示物，它成为铭勇。",
    "Evolve": "进化～每当由你操控的生物进场时，若其力量或防御力大于此生物，在此生物上放置一个+1/+1指示物。",
    "Undying": "不息～若此生物死去时没有+1/+1指示物，将它在其拥有者操控下移回战场，上面有一个+1/+1指示物。",
    "Persist": "留存～若此生物死去时没有-1/-1指示物，将它在其拥有者操控下移回战场，上面有一个-1/-1指示物。",
}
NUMBERED = {"Renown", "Rampage", "Bushido", "Toxic"}
PASSIVE = {"Indestructible", "Infect", "Wither", "Toxic", "Shadow"}
EXTRA = TRIGGERS.keys() | PASSIVE
ALLOWED = EXTRA | COMBAT_KEYWORDS | {"Hexproof", "Shroud", "Menace", "Fear"}


def profile(script):
    """Return all required checks and generated trigger text, or defer the whole card."""
    lines = script.strip().splitlines()
    if (len(lines) < 6 or not lines[0].startswith("Name:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG])(?: [WUBRG])*", lines[1])
            or not re.fullmatch(r"Types:(?:Legendary )?(?:Artifact |Enchantment )?Creature [\w -]+", lines[2])
            or not re.fullmatch(r"PT:\d+/[1-9]\d*", lines[3]) or not lines[-1].startswith("Oracle:")):
        return
    keys = {}
    for line in lines[4:-1]:
        if not line.startswith("K:"):
            return
        kind, sep, number = line[2:].partition(":")
        if kind not in ALLOWED or kind in keys:
            return
        if not (re.fullmatch("[1-9]", number) if kind in NUMBERED else not sep):
            return
        keys[kind] = number
    if len(keys.keys() & EXTRA) != 1:
        return
    printed = re.sub(r" \([^()]*\)", "", lines[-1][7:]).replace("\\n", ";")
    if sorted(x.strip().lower() for x in re.split("[;,]", printed)) != sorted(
            (k + " " + n).strip().lower() for k, n in keys.items()):
        return
    kind, = keys.keys() & EXTRA
    return kind, TRIGGERS.get(kind, "").format(n=keys[kind]), sorted(keys)


def fingerprint(text):
    return hashlib.sha256(text.encode()).hexdigest()


def approved(rev, scripts, zh):
    import modular
    import target_chain
    path = Path(os.environ.get("MTGB_SA_TRIAL", APPROVED))
    if path == APPROVED and not path.exists():
        return {}
    data = json.loads(path.read_text(encoding="utf8"))
    if rev != data["engine"]:
        raise ValueError("Revalidate keyword profiles after SA revision change")
    rows = {}
    for name, sha in data["cards"].items():
        script, = scripts[name]
        check = data["checks"][name]
        spec = profile(script)
        if check["kind"] == "Entry":
            import entry_profiles
            if entry_profiles.profile(script) != check:
                raise ValueError(f"Revalidate entry profile: {name}")
        elif check["kind"] == "StaticScope":
            import static_scope
            if static_scope.profile(script) != check:
                raise ValueError(f"Revalidate static effect: {name}")
        elif check["kind"] == "CreatureAura":
            import creature_aura
            if creature_aura.profile(script) != check:
                raise ValueError(f"Revalidate creature Aura: {name}")
        elif check["kind"] == "Modular":
            if (modular.profile(script) or target_chain.profile(script)) != check:
                raise ValueError(f"Revalidate trigger module: {name}")
        elif not spec or (spec[0], spec[1], spec[2]) != (check["kind"],check["trigger"],check["keys"]):
            raise ValueError(f"Revalidate keyword text: {name}")
        if not zh.get(name) or sha != fingerprint(script):
            raise ValueError(f"Revalidate SA keyword profile: {name}")
        rows[name] = (script, check)
    return rows
