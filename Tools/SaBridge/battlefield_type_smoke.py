"""Check live creature, sickness and type fields on both seats of real SA games."""
from collections import Counter

from counter_smoke import cast_from_hand, main
from land_smoke import table


def ready(t):
    t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN1"
              and not t.view["stackItems"] and t.request["kind"] == "InputPassPriority")


def play(t, name):
    cast_from_hand(t, name)
    ready(t)


def check(t, name, creature):
    card = next(c for c in t.own["battlefield"] if c["name"] == name)
    assert card["creature"] == card["hasSicknessState"] == creature, name
    assert ("Creature" in card["currentType"].split()) == creature, name
    assert creature or not card["summoningSick"], name
    return card


def station(full):
    ship = "Susurian Dirgecraft"
    lands = ["Swamp"] + ["Forest"] * 4
    order = lands[:3] + ["Centaur Courser", "Rumbling Baloth", "Forest", ship] + ["Forest"] * 53
    with table(Counter(order), 1, main_order=order) as t:
        for i, land in enumerate(lands):
            main(t, 2*i+1)
            play(t, land)
            if i >= 2:
                play(t, ["Centaur Courser", "Rumbling Baloth", ship][i-2])
        check(t, ship, False)
        main(t, 11)
        for count, pilot in [(3, "Centaur Courser"), (7, "Rumbling Baloth")]:
            t.use("battlefield", ship)
            if not t.view["stackItems"]:
                t.choose("card:" + str(check(t, pilot, True)["id"]))
            ready(t)
            card = check(t, ship, count == 7)
            assert [(c["kind"], c["count"]) for c in card["counters"]] == [("CHARGE", count)]
            assert ("FLYING" in card["keywords"]) == (count == 7)
            if not full:
                break
        t.forward(lambda: t.request["kind"] == "InputAttack")
        attack = f"attack:{card['id']}:player:2"
        assert (attack in t.options) == full
        t.choose(attack, reject=not full)
        if full:
            t.choose("ok")
            t.forward(lambda: t.opp["life"] < 20)
            assert t.opp["life"] == 16


def change_types(aura, source_land, new_type):
    land, vehicle, pilot = "Mutavault", "Sky Skiff", "Centaur Courser"
    god = "Nylea, God of the Hunt"
    order = [land, "Forest", vehicle, pilot, "Forest", "Forest", "Rumbling Baloth",
             god, source_land, aura, "Runeclaw Bear"] + ["Forest"] * 49
    with table(Counter(order), 1, main_order=order) as t:
        for i, source in enumerate([land, "Forest", "Forest", "Forest"]):
            main(t, 2*i+1)
            play(t, source)
            if i in (1, 2):
                play(t, vehicle if i == 1 else pilot)
        check(t, vehicle, False)
        check(t, land, False)
        key = "card:" + str(check(t, pilot, True)["id"])
        t.use("battlefield", vehicle)
        t.choose(key)
        ready(t)
        check(t, vehicle, True)
        t.use("battlefield", land)
        t.choose("choice:0")
        ready(t)
        assert check(t, land, True)["land"]
        main(t, 9)
        check(t, land, False)
        check(t, vehicle, False)
        play(t, source_land)
        play(t, god)
        check(t, god, False)
        main(t, 11)
        play(t, "Forest")
        play(t, "Rumbling Baloth")
        check(t, god, False)
        main(t, 13)
        play(t, "Runeclaw Bear")
        check(t, god, True)
        main(t, 15)
        cast_from_hand(t, aura)
        t.choose(key)
        ready(t)
        assert new_type in check(t, pilot, False)["currentType"].split()


def removed_abilities():
    drake = "Wind Drake"
    moon = "Imprisoned in the Moon"
    lands = ["Forest", "Island", "Island", "Forest"]
    order = lands[:3] + [drake, "Forest", "Rumbling Baloth", moon, "Dress Down"] + ["Island"] * 52
    with table(Counter(order), 1, main_order=order) as t:
        for i, source in enumerate(lands):
            main(t, 2*i+1)
            play(t, source)
            if i == 2:
                play(t, drake)
        main(t, 9)
        play(t, "Dress Down")
        card = check(t, drake, True)
        assert card["originalRules"] == "Flying" and not card["currentRules"] and not card["keywords"]
        main(t, 11)
        assert "FLYING" in check(t, drake, True)["keywords"]
        cast_from_hand(t, moon)
        t.choose("card:" + str(card["id"]))
        ready(t)
        land = check(t, drake, False)
        assert land["land"] and land["hasColorBaseline"] and land["currentColors"] == 0
        assert land["originalColors"] == 2 and land["currentRules"] == "{T}: Add {C}."
        assert check(t, moon, False)["attachedToId"] == land["id"]


if __name__ == "__main__":
    station(False)
    station(True)
    change_types("Swift Reconfiguration", "Plains", "Vehicle")
    change_types("One with the Stars", "Island", "Enchantment")
    removed_abilities()
    print("Battlefield live creature types passed")
