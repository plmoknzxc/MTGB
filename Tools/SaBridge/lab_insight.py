"""Rotate every card through a real choice from the top three cards."""

SPELL = "Reviving Vapors"
DRAINS = ("Cliffhaven Vampire", "Dina, Soul Steeper", "Epicure of Blood",
          "Marauding Blight-Priest", "Starscape Cleric")
DOUBLERS = ("Boon Reflection", "Rhox Faithmender")


def plans(rng, count, scripts):
    missing = set((SPELL,) + DRAINS + DOUBLERS).difference(scripts)
    if missing:
        raise ValueError(f"missing insight roles: {sorted(missing)}")
    # The other two cards must go to the graveyard without replacing that
    # movement. Only they are restricted. Even a second copy of the spell is
    # a valid focus, distinguished from the one on the stack by object id.
    names = sorted(scripts)
    others = [n for n in names if "\nPT:" in scripts[n] and all(
        line.startswith(("Name:", "Types:", "ManaCost:", "PT:"))
        for line in scripts[n].splitlines())]
    if len(others) < 3:
        raise ValueError("missing vanilla alternatives")
    seen = set()
    for i in range(count):
        index = i % len(names)
        if not index:
            rng.shuffle(names)
        focus = names[index]
        for _ in range(128):
            left, right = rng.sample(others, 2)
            if focus in (left, right):
                continue
            extras = [rng.choice(DRAINS)]
            if rng.randrange(2):
                extras.append(rng.choice(DOUBLERS))
            params = dict(caster=rng.randrange(4), active=rng.randrange(4), pick=rng.randrange(3))
            key = (focus, left, right, tuple(extras), *params.values())
            if key not in seen:
                seen.add(key)
                yield dict(family="insight", cards=[focus, SPELL, left, right],
                           extras=extras, params=params)
                break
        else:
            raise ValueError("exhausted unique insight boards")


def complete(cmd, row):
    spec, seats = cmd["spec"], cmd["seats"]
    (focus, spell, left, right), params = spec["cards"], spec["params"]
    caster = params["caster"] % seats
    active = params["active"] % seats
    top = [left, right]
    top.insert(params["pick"], focus)
    paths, expected = row["paths"], row["expected"]
    return (row["stage"] == "insight outcome" and spell == SPELL
            and len(paths) == 2 and len(paths[0]) == 1 and paths[0][0].startswith("card:")
            and len(paths[1]) == 2 and paths[1][0].startswith("card:")
            and paths[1][0] != paths[0][0] and paths[1][1] == "confirm-cards"
            and expected.get("caster") == caster and expected.get("priority") == active
            and expected.get("revealed") == top and expected.get("hand") == [focus]
            and expected.get("graveyard") == sorted([left, right, spell])
            and expected.get("library") == ["Island"]
            and expected.get("blocked") == [i for i in range(seats) if i != caster]
            and len(expected.get("life", [])) == seats and all(type(x) is int for x in expected["life"])
            and expected.get("drawn") == [0] * seats)
