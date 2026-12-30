"""Make tokens, sacrifice a selected token for cards, then clear the board."""
import re


# Name the independently modeled rule variants. Token makers, fodder and draw
# spells are selected from the actual catalog, including token count variants.
DRAINS = ("Zulaport Cutthroat", "Cruel Celebrant", "Vindictive Vampire", "Bastion of Remembrance")
SWEEPS = ("Damnation", "Day of Judgment", "Wrath of God", "Fumigate", "Kaya's Wrath")
ENTRIES = ("Impact Tremors", "Witty Roastmaster", "Corpse Knight", "Mirkwood Bats",
           "Impassioned Orator", "Elas il-Kor, Sadistic Pilgrim")
VISITORS = ("Soul Warden", "Essence Warden")
MAKE = re.compile(r"Create (?:two|three|four) [1-4]/[1-4] [\w -]+ creature tokens"
                  r"(?: with (?:flying|haste|vigilance|reach))?\.")
DRAW = re.compile(r"As an additional cost to cast this spell, sacrifice an? "
                  r"(?:artifact or )?creature\.\\nDraw two cards\."
                  r"(?: If the sacrificed creature was legendary, draw three cards instead\.)?")


def plans(rng, count, scripts):
    """Generate unique boards. Each optional card has a stable controller."""
    makers, fodder, outlets = [], [], []
    for name, script in sorted(scripts.items()):
        if " // " in name or "ALTERNATE" in script:
            continue
        fields = dict(line.split(":", 1) for line in script.splitlines() if ":" in line)
        types, text = fields.get("Types", "").split(), fields.get("Oracle", "")
        if (types[:1] == ["Creature"] and fields.get("PT") == "2/2" and not text
                and fields.keys() <= {"Name", "Types", "PT", "ManaCost", "Oracle"}):
            fodder.append(name)
        if types in (["Sorcery"], ["Instant"]):
            if MAKE.fullmatch(text):
                makers.append(name)
            if DRAW.fullmatch(text):
                outlets.append(name)
    if not makers or not outlets or not fodder:
        raise ValueError("missing token, sacrifice or vanilla creature roles")
    missing = set(DRAINS + SWEEPS + ENTRIES + VISITORS).difference(scripts)
    if missing:
        raise ValueError(f"missing chain role cards: {sorted(missing)}")
    # Cycle independent role permutations so even a short run samples each
    # trigger type. The last opponent always has another creature to lose.
    pools = {}
    def pick(group):
        key = tuple(group)
        if not pools.get(key):
            pools[key] = list(group)
            rng.shuffle(pools[key])
        return pools[key].pop()

    seen = set()
    for _ in range(max(1, count * 20)):
        if len(seen) >= count:
            return
        own = pick(DRAINS)
        foe = rng.choice([n for n in DRAINS if n != own])
        cards = [pick(makers), pick(outlets), pick(SWEEPS), own, foe, pick(fodder)]
        extras = [pick(ENTRIES)]
        if rng.randrange(2):
            extras.append(pick(VISITORS))
        if rng.randrange(2):
            extras.append(rng.choice([n for n in fodder if n != cards[-1]]))
        last = bool(rng.randrange(2))
        key = (tuple(cards), tuple(extras), last)
        if key not in seen:
            seen.add(key)
            yield dict(family="chain", cards=cards, extras=extras, params={"last": last})
    if len(seen) != count:
        raise ValueError("exhausted unique chain boards")
