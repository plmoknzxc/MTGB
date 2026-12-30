"""Restrictions must hold in both seat views and on submitted wire actions."""
from land_smoke import table
from static_smoke import main, permanent


def second(t):
    t.forward(lambda: t.seat != t.first and t.view["turn"] == 2
              and t.view["phase"] == "MAIN1" and not t.view["stackCount"])


def play_other(t, name):
    hand = t.frame["views"][2-t.first]["players"][2-t.first]["hand"]
    t.choose("card:" + str(next(c["id"] for c in hand if c["name"] == name)))


def targeting(first, name, keyword):
    with table({"Taiga": 25, name: 15, "Shock": 20}, first,
               opponent={"Mountain": 30, "Shock": 30}) as t:
        t.use("hand", "Taiga")
        t.use("hand", name)
        second(t)
        c = permanent(t.own, name)
        assert c["keywords"] == [keyword]
        target = "card:" + str(c["id"])
        play_other(t, "Mountain")
        play_other(t, "Shock")
        assert t.request["kind"] == "InputSelectTargets" and target not in t.options
        t.choose(target, reject=True)
        t.choose("cancel")
        main(t, 3)
        before = t.own
        t.use("hand", "Shock")
        assert t.request["kind"] == "InputSelectTargets"
        assert (target in t.options) == (keyword == "HEXPROOF")
        if keyword == "HEXPROOF":
            t.choose(target)
            main(t, 3)
            assert not any(x["id"] == c["id"] for x in t.own["battlefield"])
        else:
            t.choose(target, reject=True)
            t.choose("cancel")
            assert t.own == before


def walk(first, land):
    with table({"Mountain": 30, "Mountain Goat": 30}, first,
               opponent={land: 30, "Steel Wall": 30}) as t:
        t.use("hand", "Mountain")
        t.use("hand", "Mountain Goat")
        second(t)
        play_other(t, land)
        play_other(t, "Steel Wall")
        main(t, 3)
        goat = permanent(t.own, "Mountain Goat")
        assert goat["keywords"] == ["LANDWALK"]
        wall = permanent(t.opp, "Steel Wall")
        block = f"block:{wall['id']}:{goat['id']}"
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.request["kind"] == "InputBlock" or t.view["phase"] == "MAIN2")
        if land == "Mountain":
            assert block not in t.options
            t.choose(block, reject=True)
        else:
            t.choose(block)
            t.choose("ok")
        t.forward(lambda: t.view["phase"] == "MAIN2")
        assert t.opp["life"] == (19 if land == "Mountain" else 20)


def power_limit(first, before):
    # The attacker gives the opposing 1/1 +3/+3. The same 4/4 is illegal
    # before declaration, but remains blocking if it grew afterwards.
    name = "Goldmeadow Dodger"
    with table({"Savannah": 24, "Giant Growth": 16, name: 20}, first,
               opponent={"Forest": 30, "Llanowar Elves": 30}) as t:
        t.use("hand", "Savannah")
        t.use("hand", name)
        second(t)
        play_other(t, "Forest")
        play_other(t, "Llanowar Elves")
        main(t, 3)
        elf = permanent(t.opp, "Llanowar Elves")["id"]
        block = f"block:{elf}:{permanent(t.own, name)['id']}"
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        if not before:
            t.forward(lambda: t.request["kind"] == "InputBlock")
            t.choose(block)
            t.choose("ok")
        t.use("hand", "Giant Growth")
        t.choose(f"card:{elf}")
        t.forward(lambda: not t.view["stackCount"])
        assert permanent(t.opp, "Llanowar Elves")["power"] == 4
        t.forward(lambda: t.request["kind"] == "InputBlock" or t.view["phase"] == "MAIN2")
        if before:
            assert block not in t.options
            t.choose(block, reject=True)
        t.forward(lambda: t.view["phase"] == "MAIN2")
        assert t.opp["life"] == (19 if before else 20)
        assert (name in t.own["graveyard"]) == (not before)


if __name__ == "__main__":
    for seat in (1, 2):
        targeting(seat, "Gladecover Scout", "HEXPROOF")
        targeting(seat, "Elvish Lookout", "SHROUD")
        walk(seat, "Mountain")
        walk(seat, "Island")
        power_limit(seat, True)
        power_limit(seat, False)
    print("PASS targeting permissions, landwalk and growth before/after blocks from both seats")
