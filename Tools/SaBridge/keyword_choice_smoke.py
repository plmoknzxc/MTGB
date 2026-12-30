"""Choose temporary keywords from a trigger, a spell and an activation via the public SA wire."""
from collections import Counter

from land_smoke import table


WINGNUT = "Wingnut, Bat on the Belfry"


def check_keywords(t, name, wanted):
    for view in t.frame["views"]:
        board = view["players"][t.first - 1]["battlefield"]
        card, = [c for c in board if c["name"] == name]
        assert card["keywords"] == wanted, (name, card["keywords"])


def choose_keyword(t, labels, option, recipient, expected):
    t.forward(lambda: t.request["kind"] == "dialog" or t.view["phase"] != "MAIN1")
    assert t.seat == t.first and t.request["kind"] == "dialog", t.request
    assert t.options == {f"choice:{i}": label for i, label in enumerate(labels)}, t.options
    t.choose(f"choice:{len(labels)}", reject=True)
    t.choose(f"choice:{option}")
    t.forward(lambda: not t.view["stackItems"])
    check_keywords(t, recipient, [expected])
    next_turn = t.view["turn"] + 1
    t.forward(lambda: t.view["turn"] == next_turn and t.view["phase"] == "MAIN1")
    check_keywords(t, recipient, [])


def wingnut(first, option, expected):
    order = [WINGNUT, "Memnite"] + ["Mountain"] * 58
    with table(Counter(order), first, main_order=order) as t:
        t.use("hand", "Mountain")
        t.forward(lambda: t.seat == first and t.view["turn"] == 3 and t.view["phase"] == "MAIN1")
        t.use("hand", "Mountain")
        t.use("hand", WINGNUT)
        t.forward(lambda: not t.view["stackItems"])
        check_keywords(t, WINGNUT, [])
        t.use("hand", "Memnite")
        choose_keyword(t, ("飞行", "威慑", "敏捷"), option, WINGNUT, expected)


def orcish_medicine(first):
    order = ["Orcish Medicine", "Memnite"] + ["Swamp"] * 58
    with table(Counter(order), first, main_order=order) as t:
        t.use("hand", "Swamp")
        t.use("hand", "Memnite")
        t.forward(lambda: t.seat == first and t.view["turn"] == 3 and t.view["phase"] == "MAIN1")
        t.use("hand", "Swamp")
        t.use("hand", "Orcish Medicine")
        assert t.request["kind"] == "InputSelectTargets"
        t.use("battlefield", "Memnite")
        choose_keyword(t, ("系命", "不灭"), first - 1, "Memnite", ("LIFELINK", "INDESTRUCTIBLE")[first - 1])
        assert any(c["name"] == "Orc Army Token" for c in t.own["battlefield"])


def lunar_avenger(first):
    name = "Lunar Avenger"
    order = [name] + ["Swamp"] * 59
    with table(Counter(order), first, main_order=order) as t:
        for turn in range(1, 14, 2):
            t.forward(lambda: t.seat == first and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
            t.use("hand", "Swamp")
        t.use("hand", name)
        t.forward(lambda: not t.view["stackItems"])
        assert t.use("battlefield", name)["power"] == 3
        t.choose("choice:0")  # Activate by removing the one sunburst counter.
        choose_keyword(t, ("飞行", "先攻", "敏捷"), 1, name, "FIRST_STRIKE")
        assert next(c for c in t.own["battlefield"] if c["name"] == name)["power"] == 2


if __name__ == "__main__":
    for seat in (1, 2):
        for index, keyword in enumerate(("FLYING", "MENACE", "HASTE")):
            wingnut(seat, index, keyword)
        orcish_medicine(seat)
        lunar_avenger(seat)
    print("KWChoice: Wingnut, Orcish Medicine and Lunar Avenger, both seats, rejection, effect and expiry OK")
