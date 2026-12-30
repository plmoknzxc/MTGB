"""Build independently reducible LIFO spell chains against vanilla permanents."""
import re


def _pools(scripts):
    bodies, attacks, pumps, instants = [], [], [], []
    for name, script in sorted(scripts.items()):
        lines = script.splitlines()
        info = dict(line.split(":", 1) for line in lines if ":" in line)
        types = info.get("Types", "")
        text = info.get("Oracle", "")
        if ("Creature" in types.split() and not text
                and re.fullmatch(r"\d+/[1-9]\d*", info.get("PT", ""))
                and all(line.startswith(("Name:", "Types:", "ManaCost:", "PT:", "Oracle:"))
                        for line in lines)):
            bodies.append(name)
            continue
        if (types not in ("Instant", "Sorcery") or len(lines) != 5
                or not re.fullmatch("[0-9 WUBRG]+", info.get("ManaCost", ""))
                or "Cost$ " in script or not any(line.startswith("A:SP$ ") for line in lines)):
            continue
        pump = re.fullmatch(r"Target creature gets ([+-]\d+)/([+-]\d+) until end of turn\.", text)
        damage = re.fullmatch(
            r".+ deals \d+ damage to (?:any target|target creature|target creature or planeswalker)\.", text)
        if damage or text == "Destroy target creature." or (pump and int(pump[2]) < 0):
            attacks.append(name)
        elif pump:
            if types == "Instant":
                pumps.append(name)
        else:
            continue
        if types == "Instant":
            instants.append(name)
    if not all((bodies, attacks, pumps, instants)):
        raise ValueError("missing vanilla, pump, attack or instant script pool")
    return bodies, attacks, pumps, instants


def plans(rng, count, scripts):
    """Every response can target the creature or the immediately preceding spell.

    Removing any extra therefore preserves a legal sequence of casts. Recompute
    every target and all seat assignments from the reduced sequence on replay.
    """
    bodies, attacks, pumps, instants = _pools(scripts)
    counters = ["Counterspell", "Negate", "Cancel", "Dissipate"]
    escape = ["Unsummon", "Drown in Shapelessness", "Cloudshift", "Flicker of Fate"]
    shields = ["Dive Down", "Blossoming Defense", "Ranger's Guile", "Snakeskin Veil",
               "Tamiyo's Safekeeping", "Adamant Will"]
    missing = set(counters + escape + shields) - scripts.keys()
    if missing:
        raise ValueError(f"missing stack responses: {sorted(missing)}")
    rng.shuffle(bodies)
    rng.shuffle(attacks)
    seen = set()
    for i in range(count):
        # Rotate the 4x4 interaction grid on each pass. Otherwise a pool
        # divisible by 16 always pairs a given attack with the same roles.
        cycle, index = divmod(i, len(attacks))
        answer_pool = [shields, escape, pumps, counters][(index + cycle) % 4]
        response_pool = [instants, counters, escape[:2], pumps][(index // 4 + cycle // 4) % 4]
        for _ in range(128):
            answer = rng.choice(answer_pool)
            # Include split damage, nested counters, target changes, and
            # counterspells protecting an earlier response from a counter.
            extras = [rng.choice(response_pool)]
            for _ in range(rng.randrange(4)):
                extras.append(rng.choice(rng.choice([instants, counters, pumps])))
            cards = [bodies[i % len(bodies)], attacks[index], answer]
            key = tuple(cards + extras)
            if key not in seen:
                seen.add(key)
                yield dict(family="stack", cards=cards, extras=extras, params={})
                break
        else:
            raise ValueError("exhausted unique stack chains")

