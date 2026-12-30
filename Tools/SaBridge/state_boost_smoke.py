"""Check existing public stat and keyword fields through real changes of state."""
from counter_smoke import main
from land_smoke import table
from pump_smoke import resolve


def check(t, name, power, toughness, keyword=None, baseline=None):
    card, = [c for c in t.own["battlefield"] if c["name"] == name]
    assert (card["power"], card["toughness"]) == (power, toughness)
    expected = [keyword] if keyword else []
    assert card["keywords"] == card.get("grantedKeywords", []) == expected
    assert card.get("hasStatBaseline", False) == bool(baseline)
    if baseline:
        assert (card["basePower"], card["baseToughness"]) == baseline


def turn_changes(first):
    with table({"Plains": 20, "Mesa Lynx": 20, "Pouncing Lynx": 20}, first) as t:
        t.use("hand", "Plains")
        main(t, 3)
        t.use("hand", "Plains")
        t.use("hand", "Mesa Lynx")
        resolve(t)
        main(t, 5)
        t.use("hand", "Pouncing Lynx")
        resolve(t)
        for turn in (5, 6, 7):
            main(t, turn)
            own = turn != 6
            check(t, "Mesa Lynx", 2, 1 if own else 3, baseline=None if own else (2, 1))
            check(t, "Pouncing Lynx", 2, 1, "FIRST_STRIKE" if own else None)


def local_state(first):
    for land, name, spell, base, result in [
        ("Plains", "Auriok Glaivemaster", "Shuko", (1, 1), (3, 2, "FIRST_STRIKE")),
        ("Forest", "Baloth Pup", "Battlegrowth", (3, 1), (4, 2, "TRAMPLE")),
        ("Plains", "Skyrider Trainee", "Holy Strength", (3, 3), (4, 5, "FLYING")),
    ]:
        aura = spell == "Holy Strength"
        counts = (36, 14, 10) if aura else (25, 19, 16)
        with table(dict(zip((land, name, spell), counts)), first) as t:
            for turn in range(1, 10 if aura else 4, 2):
                main(t, turn)
                t.use("hand", land)
            t.use("hand", name)
            resolve(t)
            check(t, name, *base)
            main(t, 11 if aura else 5)
            t.use("hand", spell)
            if spell == "Shuko":
                resolve(t)
                t.use("battlefield", spell)
            t.use("battlefield", name)
            check(t, name, *base)
            resolve(t)
            check(t, name, *result, baseline=base)


if __name__ == "__main__":
    for seat in (1, 2):
        turn_changes(seat)
        local_state(seat)
        print("PASS active player, equipment, counters and auras", seat)
