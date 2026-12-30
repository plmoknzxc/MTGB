"""Colour protection in the existing targeting, battlefield and damage views."""
from counter_smoke import main
from evasion_smoke import second, play_other
from land_smoke import table
from pump_smoke import resolve


def red_source(first, name, immune):
    with table({"Plains": 34, name: 26}, first,
               opponent={"Mountain": 25, "Shock": 15, "Pyroclasm": 20}) as t:
        t.use("hand", "Plains")
        second(t)
        play_other(t, "Mountain")
        main(t, 3)
        t.use("hand", "Plains")
        t.use("hand", name)
        main(t, 4)
        creature, = [c for c in t.own["battlefield"] if not c["land"]]
        assert creature["keywords"].count("PROTECTION") == 1
        target = "card:" + str(creature["id"])
        play_other(t, "Mountain")
        play_other(t, "Shock")
        assert t.request["kind"] == "InputSelectTargets"
        assert (target in t.options) == (not immune)
        if immune:
            t.choose(target, reject=True)
        t.choose("cancel")
        play_other(t, "Pyroclasm")
        resolve(t)
        assert (creature in t.own["battlefield"]) == immune
        assert (name in t.own["graveyard"]) != immune


def marker(first, name, cost):
    with table({"Tundra": 40, name: 20}, first) as t:
        for i in range(cost):
            main(t, 2*i + 1)
            t.use("hand", "Tundra")
        t.use("hand", name)
        resolve(t)
        creature, = [c for c in t.own["battlefield"] if not c["land"]]
        assert creature["keywords"].count("PROTECTION") == 1


if __name__ == "__main__":
    for first in (1, 2):
        red_source(first, "Freewind Falcon", True)
        red_source(first, "White Knight", False)
        marker(first, "Paladin en-Vec", 3)
        marker(first, "Iridescent Angel", 7)
        print("PASS protection marker, targeting and damage", first)
