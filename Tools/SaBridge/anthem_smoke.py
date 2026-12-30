"""Contrast continuous boosts with the one-shot Charge test in pump_all_smoke."""
from counter_smoke import cast_from_hand
from land_smoke import table
from pump_smoke import main, resolve


def check(t, count, bonus):
    for view in t.frame["views"]:
        cards = [c for c in view["players"][t.first - 1]["battlefield"] if c["name"] == "Ornithopter"]
        assert len(cards) == count
        for c in cards:
            assert (c["power"], c["toughness"]) == (bonus, 2 + bonus)
            if bonus:
                assert c["hasStatBaseline"] and (c["basePower"], c["baseToughness"]) == (0, 2)


def winds(first):
    with table({"Island": 24, "Ornithopter": 20, "Favorable Winds": 16}, first) as t:
        t.use("hand", "Island")
        t.use("hand", "Ornithopter")
        resolve(t)
        main(t, 3)
        t.use("hand", "Island")
        t.use("hand", "Favorable Winds")
        check(t, 1, 0)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["description"] == "眷顾之风" and not item.get("targets")
        resolve(t)
        check(t, 1, 1)
        t.use("hand", "Ornithopter")
        resolve(t)
        check(t, 2, 1)
        main(t, 5)
        check(t, 2, 1)


def slivers(first):
    with table({"Island": 28, "Winged Sliver": 16, "Boomerang": 16}, first,
               opponent={"Mountain": 30, "Striking Sliver": 30}) as t:
        for turn in (1, 2, 3, 4, 5, 7):
            main(t, turn)
            if turn < 4:
                cast_from_hand(t, "Mountain" if turn == 2 else "Island")
            if turn == 1:
                continue
            cast_from_hand(t, {2: "Striking Sliver", 3: "Winged Sliver", 4: "Striking Sliver",
                               5: "Boomerang", 7: "Boomerang"}[turn])
            if turn >= 5:
                owner = t.opp if turn == 5 else t.own
                target = next(c for c in owner["battlefield"] if c["name"].endswith(" Sliver"))
                t.choose("card:" + str(target["id"]))
            resolve(t)
            for view in t.frame["views"]:
                for side in view["players"]:
                    mine = side["seat"] == first
                    cards = [c for c in side["battlefield"] if c["name"].endswith(" Sliver")]
                    flying = 3 <= turn < 7
                    assert len(cards) == (int(flying) if mine else 1 + int(turn == 4))
                    expected = (["FLYING"] if flying else []) + ([] if mine else ["FIRST_STRIKE"])
                    for card in cards:
                        assert sorted(card["keywords"]) == sorted(expected)
                        assert sorted(card["grantedKeywords"]) == sorted(expected)
                        assert not card.get("counters") and not card.get("hasStatBaseline")


if __name__ == "__main__":
    for seat in (1, 2):
        winds(seat)
        slivers(seat)
        print("PASS Favorable Winds, early and late entrants across turns", seat)
        print("PASS global and friendly Sliver grants, duplicate source and removal", seat)
