"""Check conditional mana at both seats using the actual SA room protocol."""
from catalog import fixed_mana_amounts, safe_family
from counter_smoke import cast_from_hand, main
from land_smoke import table


VERGE = "Floodfarm Verge"
MOX = "Mox Opal"
TEMPLE = "Temple of the False God"


def guard():
    line = "A:AB$ Mana | Cost$ T | Produced$ C C | SpellDescription$ Add {C}{C}."
    assert fixed_mana_amounts(line) == line.replace("C C", "C | Amount$ 2")
    for other in ("U B", "Combo U B", "C | Amount$ 2", "C C | Amount$ 2"):
        variant = line.replace("C C", other)
        assert fixed_mana_amounts(variant) == variant
    script = ("Name:Floodfarm Verge\nManaCost:no cost\nTypes:Land\n"
              "A:AB$ Mana | Cost$ T | Produced$ W | SpellDescription$ Add {W}.\n"
              "A:AB$ Mana | Cost$ T | Produced$ U | IsPresent$ Plains.YouCtrl,Island.YouCtrl | SpellDescription$ Add {U}.\n"
              "Oracle:{T}: Add {W}.\\n{T}: Add {U}. Activate only if you control a Plains or an Island.")
    assert safe_family(script)
    for old, new in [("Plains.YouCtrl", "Plains.OppCtrl"), ("Island.YouCtrl", "Swamp.YouCtrl"),
                     ("Produced$ U", "Produced$ B"), ("Produced$ W", "Produced$ R"),
                     ("IsPresent$", "IsPresent$ Swamp | IsPresent$"),
                     (" or an Island.", " and an Island."), ("Cost$ T", "Cost$ T PayLife<1>")]:
        assert not safe_family(script.replace(old, new)), new


def key(card):
    return "card:" + str(card["id"])


def permanent(t, name):
    return next(c for c in t.own["battlefield"] if c["name"] == name)


def no_play(t, name):
    cards = [c for c in t.own["hand"] if c["name"] == name]
    assert cards and all(key(c) not in t.options for c in cards), (name, t.options)
    t.choose(key(cards[0]), reject=True)


def resolve(t, name):
    t.use("hand", name)
    t.forward(lambda: not t.view["stackCount"] and t.seat == t.first
              and t.request["kind"] == "InputPassPriority")


def tap_and_restore(t, name, symbol, choices="", amount=1):
    before = t.own
    t.use("battlefield", name)
    if choices:
        assert set(t.options.values()) == {"取消"} | {"{" + c + "}" for c in choices}
        t.color(symbol)
    assert t.own["manaPool"] == [amount if c == symbol else 0 for c in "WUBRGC"]
    assert sum(c["tapped"] for c in t.own["battlefield"] if c["name"] == name) == 1
    t.choose("undo-mana")
    assert t.own == before and "undo-mana" not in t.options


def verge(first):
    blue = "Merfolk of the Pearl Trident"
    with table({"Plains": 18, VERGE: 24, blue: 18}, first,
               opponent={"Island": 36, "Boomerang": 24}) as t:
        t.use("hand", VERGE)
        main(t, 2)
        cast_from_hand(t, "Island")
        main(t, 3)
        # An opponent's Island doesn't enable blue mana. A single legal
        # output taps directly, with no redundant colour prompt.
        tap_and_restore(t, VERGE, "W")
        no_play(t, blue)
        t.use("hand", "Plains")
        tap_and_restore(t, VERGE, "U", "WU")
        resolve(t, blue)
        assert permanent(t, blue) and permanent(t, VERGE)["tapped"]
        assert not permanent(t, "Plains")["tapped"] and not any(t.own["manaPool"])
        main(t, 4)
        cast_from_hand(t, "Island")
        cast_from_hand(t, "Boomerang")
        t.choose(key(permanent(t, "Plains")))
        main(t, 5)
        assert not any(c["name"] == "Plains" for c in t.own["battlefield"])
        tap_and_restore(t, VERGE, "W")
        no_play(t, blue)


def metalcraft(first):
    with table({MOX: 18, "Memnite": 24, "Shock": 18}, first,
               opponent={"Island": 36, "Unsummon": 24}) as t:
        resolve(t, MOX)
        resolve(t, "Memnite")
        old = key(permanent(t, MOX))
        assert old not in t.options
        t.choose(old, reject=True)
        no_play(t, "Shock")
        resolve(t, "Memnite")
        tap_and_restore(t, MOX, "R", "WUBRG")
        t.use("hand", MOX)
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert "传奇" in t.request["message"] and t.seat == first
        assert len(t.options) == 2 and old in t.options
        assert all(o["card"]["name"] == MOX for o in t.request["options"])
        t.choose(old)
        t.choose("ok")
        assert t.own["graveyard"] == [MOX] and key(permanent(t, MOX)) == old
        t.use("hand", "Shock")
        t.choose("player:" + str(3 - first))
        assert permanent(t, MOX)["tapped"] and not any(t.own["manaPool"])
        main(t, 2)
        assert t.opp["life"] == 18
        cast_from_hand(t, "Island")
        cast_from_hand(t, "Unsummon")
        t.choose(key(permanent(t, "Memnite")))
        main(t, 3)
        # The second Opal is in the graveyard, and the bounced Memnite
        # is in hand. Neither counts toward metalcraft.
        assert len(t.own["battlefield"]) == 2 and not permanent(t, MOX)["tapped"]
        assert old not in t.options
        no_play(t, "Shock")
        resolve(t, "Memnite")
        tap_and_restore(t, MOX, "G", "WUBRG")


def five_lands(first):
    with table({TEMPLE: 42, "Mind Stone": 18}, first) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", TEMPLE)
            assert all(key(c) not in t.options for c in t.own["battlefield"])
            no_play(t, "Mind Stone")
            main(t, turn + 1)
            cast_from_hand(t, "Island")
        main(t, 9)
        assert len(t.own["battlefield"]) == len(t.opp["battlefield"]) == 4
        no_play(t, "Mind Stone")
        t.use("hand", TEMPLE)
        assert all(key(c) in t.options for c in t.own["battlefield"])
        tap_and_restore(t, TEMPLE, "C", amount=2)
        resolve(t, "Mind Stone")
        assert permanent(t, "Mind Stone") and not any(t.own["manaPool"])
        assert sum(c["tapped"] for c in t.own["battlefield"] if c["name"] == TEMPLE) == 1


if __name__ == "__main__":
    guard()
    for seat in (1, 2):
        for test in (verge, metalcraft, five_lands):
            test(seat)
            print("PASS", test.__name__, seat)
