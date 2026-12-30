"""Cast permanent spells with just enough mana against taxes and other permanents."""
import re


TAX = ("Sphere of Resistance", "Grand Arbiter Augustin IV")
NONCREATURE_TAX = ("Vryn Wingmare", "Thorn of Amethyst", "Thalia, Guardian of Thraben",
                   "Glowrider")
SPELL = ("Spellshock",)
NONCREATURE = ("Kambal, Consul of Allocation", "Ruric Thar, the Unbowed")
ANTHEMS = ("Glorious Anthem", "Gaea's Anthem", "Benalish Marshal", "Spear of Heliod")
ENTER = ("Impact Tremors", "Witty Roastmaster", "Corpse Knight", "Impassioned Orator",
         "Essence Warden", "Soul Warden", "Authority of the Consuls")
SUPPRESS = ("Torpor Orb", "Hushwing Gryff", "Tocatli Honor Guard", "Hushbringer")
ENTRY_TRIGGER = re.compile(r"^T:Mode\$ ChangesZone(?:All)? .*Destination\$ Battlefield", re.MULTILINE)

# Use the ordinary, fixed cost of the front face. This model predicts a body,
# tapped state and life totals. Exclude scripts whose own immediate effects can
# change those predictions, including effects encoded by keyword alone.
VARIABLE = re.compile(
    r"^(?:A:SP\$|R:|AlternateMode:|"
    r"T:Mode\$ (?:LifeGained|LifeLost|"
    r"Always|Damage|SpellCast .*TriggerZones\$ Stack)|"
    r"S:Mode\$ (?:Continuous|DisableTriggers|Panharmonicon|CantGainLife|CantChangeLife|"
    r"CantCast|CantBeCast|ManaRestriction|RaiseCost .*EffectZone\$ All|"
    r"ReduceCost|AlternativeCost|SetCost)|"
    r"K:(?:etbCounter|ETBReplacement|Morph|Megamorph|Disguise|Cascade|Riot|Devour|"
    r"Unleash|Sunburst|Bloodthirst|Tribute|Amplify|Graft|Modular|Exploit|Fabricate|"
    r"Backup|Haunt|Champion|Affinity|Convoke|Improvise|Impending|Delve|Evoke|Dash|Warp|Blitz|"
    r"Prototype|Emerge|Mutate|Bestow|AlternateAdditionalCost))", re.MULTILINE)


def candidates(scripts):
    for name, text in sorted(scripts.items()):
        if " // " in name or "ALTERNATE" in text:
            continue
        fields = dict(line.split(":", 1) for line in text.splitlines() if ":" in line)
        types = set(fields.get("Types", "").split())
        if (not types.intersection({"Creature", "Artifact", "Enchantment", "Planeswalker"})
                or types.intersection({"Land", "Saga", "Class", "Room", "Aura"})
                or not re.fullmatch(r"(?:[WUBRGC]|\d+)(?: (?:[WUBRGC]|\d+))*",
                                    fields.get("ManaCost", ""))
                or VARIABLE.search(text)):
            continue
        creature = "Creature" in types
        if creature and not re.fullmatch(r"\d+/[1-9]\d*", fields.get("PT", "")):
            continue
        if not creature and ENTRY_TRIGGER.search(text):
            continue
        yield name, creature


def plans(rng, count, scripts):
    missing = set(TAX + NONCREATURE_TAX + NONCREATURE + SPELL + ANTHEMS + ENTER + SUPPRESS) - scripts.keys()
    if missing:
        raise ValueError(f"missing arena role cards: {sorted(missing)}")
    pool = list(candidates(scripts))
    if not pool:
        raise ValueError("no ordinary permanent spells for arena")
    seen = set()
    while len(seen) < count:
        rng.shuffle(pool)
        for name, creature in pool:
            taxes = TAX if creature else TAX + NONCREATURE_TAX
            # Keep the suppressor when reducing a board. Without it the
            # creature's own entry abilities would need a different model.
            suppress = bool(ENTRY_TRIGGER.search(scripts[name]))
            triggers = ENTER if suppress else (ENTER if creature else NONCREATURE) + SPELL
            for _ in range(100):
                tax = rng.choice(taxes)
                cards = [name, tax]
                if suppress:
                    cards.append(rng.choice(SUPPRESS))
                extras = rng.sample(triggers, rng.randint(1, 2))
                if creature:
                    extras.append(rng.choice(ANTHEMS))
                if rng.randrange(2):
                    extras.append(rng.choice(taxes))
                key = (name, tuple(sorted(cards[1:] + extras)))
                if len(set(cards + extras)) == len(cards + extras) and key not in seen:
                    break
            else:
                raise ValueError(f"exhausted unique arena boards for {name}")
            seen.add(key)
            yield dict(family="arena", cards=cards, extras=sorted(extras),
                       params={"creature": creature})
            if len(seen) == count:
                return


def complete(cmd, row):
    spec = cmd["spec"]
    name = spec["cards"][0]
    outcome = row["expected"]
    if row["stage"] != "arena outcome" or len(row["paths"]) != 1 or not isinstance(outcome, dict):
        return False
    path = row["paths"][0]
    cost, body, life = (outcome.get(key) for key in ("cost", "body", "life"))
    if not path or not all(isinstance(v, list) for v in (cost, body, life)):
        return False
    creature = spec["params"]["creature"]
    return (bool(re.fullmatch(r"card:[1-9]\d*", path[0]))
            and outcome.get("permanent") == [name, 0, 0]
            and outcome.get("oneShort") is True and outcome.get("remaining") == 0
            and len(cost) == 6 and all(type(v) is int and v >= 0 for v in cost) and cost[5] > 0
            and len(life) == cmd["seats"] and all(type(v) is int for v in life)
            and outcome.get("suppressed") is (len(spec["cards"]) == 3)
            and (body == [] if not creature else
                 len(body) == 3 and all(type(v) is int for v in body[:2]) and type(body[2]) is bool))
