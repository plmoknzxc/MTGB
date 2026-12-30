"""Generate simultaneous combats with distinct creatures and removable support lanes."""
from collections import defaultdict
import re

# Only persistent, printed keywords that cannot add another trigger or ability
# window during combat. Rust derives damage from the original scripts afresh.
_KEYS = {
    "Flying", "Reach", "Vigilance", "Trample", "Deathtouch", "Lifelink",
    "First Strike", "Double Strike", "Indestructible", "Wither", "Shadow",
    "Skulk", "Horsemanship", "Haste", "Flash", "Hexproof", "Shroud",
    "Prowess", "Changeling",
}
_PHASES = (
    ("Flying", "Reach"), ("Double Strike", "First Strike"),
    ("Trample", "Indestructible"), ("Deathtouch", "Double Strike"),
    ("Lifelink", "Wither"), ("Vigilance", "Deathtouch"),
    ("Trample", "Lifelink"), ("First Strike", "Indestructible"),
    ("Skulk", ""), ("Horsemanship", ""), ("Wither", "First Strike"),
    ("Double Strike", "Lifelink"), ("", ""),
)


def _keywords(script):
    fields = {}
    keys = set()
    for line in script.splitlines():
        field, _, value = line.partition(":")
        if field == "K" and value in _KEYS:
            keys.add(value)
        elif field in ("Name", "Types", "ManaCost", "PT", "Oracle"):
            fields[field] = value
        else:
            return None
    types = fields.get("Types", "").split()
    if ("Creature" not in types or "Legendary" in types
            or not re.fullmatch(r"[1-7]/[1-9]", fields.get("PT", ""))):
        return None
    return keys


def plans(rng, count, scripts):
    """Pair the first two creatures and distribute further pairs across defenders."""
    by_key = defaultdict(list)
    for name in sorted(scripts):
        keys = _keywords(scripts[name])
        if keys is not None:
            by_key[""].append(name)
            for key in keys:
                by_key[key].append(name)
    phases = [(a, b) for a, b in _PHASES if by_key[a] and by_key[b]]
    if len(by_key[""]) < 8:
        raise ValueError("combat needs at least eight eligible scripted creatures")
    seen = set()
    for i in range(count):
        for _ in range(100):
            attacker, blocker = phases[i % len(phases)]
            a, b = rng.choice(by_key[attacker]), rng.choice(by_key[blocker])
            if a == b:
                continue
            # Each optional pair is a parallel combat. A single stray attacker
            # can still hit a defender after removal of its intended blocker.
            extras = rng.sample(by_key[""], 1 + i % 6)
            if a in extras or b in extras:
                continue
            identity = (a, b, *extras)
            if identity in seen:
                continue
            seen.add(identity)
            yield dict(family="combat", cards=[a, b], extras=extras, params={})
            break
        else:
            raise ValueError("combat plan exhausted its distinct combinations")

