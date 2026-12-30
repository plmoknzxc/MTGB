"""Run SA27 follow-up decisions through legal casts and both private seat views."""
from collections import Counter

from evasion_smoke import play_other
from land_smoke import table


CENOTE = "Desert Cenote"
SPECTRAL = "Spectral Adversary"
HOGAN = "Happy Hogan, Bodyguard"
POWER = "Power of Persuasion"


def scene(first, *cards, seed=819):
    # Exactly one opposing Ornithopter, so subsequent draws prove its depth.
    order = list(cards) + ["Island"] * (60 - len(cards))
    return table(Counter(order), first, opponent={"Ornithopter": 1, "Island": 59},
                 main_order=order, seed=seed)


def priority(t):
    return t.request["kind"] == "InputPassPriority"


def settle(t):
    for _ in range(30):
        if not priority(t) or not t.view["stackCount"]:
            return
        t.choose("ok")
    raise AssertionError((t.request, t.options))


def mana(t, lands, opposing_creature=False, land="Island"):
    for i in range(lands):
        t.forward(lambda: t.seat == t.first and t.view["phase"] == "MAIN1"
                  and t.view["turn"] == i * 2 + 1)
        t.use("hand", land)
        if opposing_creature and not i:
            t.forward(lambda: t.seat != t.first and t.view["phase"] == "MAIN1"
                      and t.view["turn"] == 2)
            play_other(t, "Ornithopter")


def cenote(first, colors, choose, symbol):
    with scene(first, CENOTE, *["Lightning Bolt", "Llanowar Elves"][:colors]) as t:
        t.use("hand", CENOTE)
        if colors:
            assert t.request["kind"] == "dialog" and t.seat == first
            labels = ["不选择颜色", "红色", "绿色", "红色、绿色"]
            assert list(t.options.values()) == labels[:2 ** colors], t.options
            t.choose(f"choice:{choose}")
        assert priority(t) and t.own["battlefield"][0]["tapped"]
        t.forward(lambda: t.seat == first and t.view["turn"] == 3 and t.view["phase"] == "MAIN1")
        t.use("battlefield", CENOTE)
        if choose == 3:
            outputs = {v.split(" · ")[0]: k for k, v in t.options.items() if " · " in v}
            assert set(outputs) == {"{R}", "{G}"}, t.options
            t.choose(outputs["{" + symbol + "}"])
        else:
            t.choose("choice:1" if choose else "choice:0")
        assert t.own["manaPool"] == [int(c == symbol) for c in "WUBRGC"], t.own["manaPool"]
        if choose == 3:
            # The payment planner must see the second color too, after undo.
            t.choose("undo-mana")
            assert not any(t.own["manaPool"])
            t.use("hand", "Llanowar Elves")
            settle(t)
            assert [(c["name"], c["tapped"]) for c in t.own["battlefield"]] == [
                (CENOTE, True), ("Llanowar Elves", False)]


def spectral(first, lands, paid, phased):
    with scene(first, SPECTRAL, "Memnite", "Memnite") as t:
        for _ in range(2):
            t.use("hand", "Memnite")
            settle(t)
        mana(t, lands)
        t.use("hand", SPECTRAL)
        settle(t)
        if lands >= 4:
            assert t.seat == first and "{1}{U}" in t.request["message"]
            assert list(t.options) == [f"choice:{i}" for i in range(lands // 2)]
            t.choose(f"choice:{paid}")
        if paid:
            ids = ["card:" + str(c["id"]) for c in t.own["battlefield"] if c["name"] == "Memnite"]
            assert set(t.options) == set(ids) | {"ok"}, t.options
            for target in ids[:phased]:
                t.choose(target)
            if t.request["kind"] == "InputSelectTargets":
                t.choose("ok")
            settle(t)
        assert priority(t) and not t.view["stackCount"]
        field = t.own["battlefield"]
        assert sum(c["name"] == "Island" and c["tapped"] for c in field) == 2 + 2 * paid
        assert next(c["power"] for c in field if c["name"] == SPECTRAL) == 2 + paid
        assert sum(c["name"] == "Memnite" for c in field) == 2 - phased
        if phased:
            t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1"
                      and t.view["turn"] == 2 * lands + 1)
            assert sum(c["name"] == "Memnite" for c in t.own["battlefield"]) == 2


def other_adversary(first, name, land, lands, cost, power):
    order = [name] + [land] * 59
    with table(Counter(order), first, main_order=order) as t:
        mana(t, lands, land=land)
        t.use("hand", name)
        settle(t)
        assert t.seat == first and cost in t.request["message"]
        assert list(t.options) == ["choice:0", "choice:1"]
        t.choose("choice:1")
        settle(t)
        if name == "Primal Adversary":
            t.choose(next(k for k in t.options if k.startswith("card:")))
            if t.request["kind"] == "InputSelectTargets":
                t.choose("ok")
            settle(t)
        assert priority(t) and not t.view["stackCount"]
        field = t.own["battlefield"]
        assert sum(c["name"] == land and c["tapped"] for c in field) == lands
        assert next(c["power"] for c in field if c["name"] == name) == power
        if name == "Primal Adversary":
            assert sum(c["name"] == land and c["power"] == 3 for c in field) == 1
        if name == "Tainted Adversary":
            assert sum(c["name"] == "Zombie Token" for c in field) == 2


def destination(first, name, bottom):
    lands = 6 if name == HOGAN else 3
    with scene(first, name) as t:
        mana(t, lands, opposing_creature=True)
        assert len(t.opp["battlefield"]) == 1
        target = "card:" + str(t.opp["battlefield"][0]["id"])
        t.use("hand", name)
        settle(t)
        if t.request["kind"] == "InputSelectTargets":
            assert t.seat == first
            t.choose(target)
            if t.request["kind"] == "InputSelectTargets":
                t.choose("ok")
            settle(t)
        assert t.request["kind"] == "dialog" and t.seat == 3 - first, t.request
        assert t.request["sourceCardId"] > 0 and f"card:{t.request['sourceCardId']}" != target
        if name == HOGAN:
            assert any(c["id"] == t.request["sourceCardId"] and c["name"] == name
                       for c in t.own["battlefield"])
        assert t.options == {"choice:0": "置于牌库顶下第二张" if name == HOGAN else "置于牌库顶",
                             "choice:1": "置于牌库底"}, t.options
        before = t.opp["libraryCount"]
        t.choose("choice:1" if bottom else "choice:0")
        settle(t)
        assert priority(t) and not t.view["stackCount"]
        assert t.opp["libraryCount"] == before + 1 and not t.opp["battlefield"]
        if name == HOGAN:
            assert any(c["name"] == HOGAN for c in t.own["battlefield"])
        else:
            assert name in t.own["graveyard"]
        for i in range(1 + (name == HOGAN)):
            t.forward(lambda: t.view["phase"] == "MAIN1" and t.seat != first
                      and t.view["turn"] == 2 * (lands + i))
            owner = t.frame["views"][2-first]["players"][2-first]
            assert any(c["name"] == "Ornithopter" for c in owner["hand"]) == (
                not bottom and i == int(name == HOGAN))


def chosen_color(first):
    # A single required color on entry must still produce exactly that color.
    name = "Mirage Mesa"
    with scene(first, name) as t:
        t.use("hand", name)
        assert list(t.options.values()) == ["白色", "蓝色", "黑色", "红色", "绿色"]
        t.choose("choice:4")
        t.forward(lambda: t.seat == first and t.view["turn"] == 3 and t.view["phase"] == "MAIN1")
        t.use("battlefield", name)
        t.choose("choice:0")
        assert t.own["manaPool"] == [0, 0, 0, 0, 1, 0]


def guidance(first):
    name = "Dina's Guidance"
    order = [name, "Swamp", "Forest", "Island"] + ["Memnite"] * 56
    with table(Counter(order), first, main_order=order) as t:
        for i, land in enumerate(("Island", "Forest", "Swamp")):
            t.forward(lambda: t.seat == first and t.view["turn"] == 2*i+1
                      and t.view["phase"] == "MAIN1")
            t.use("hand", land)
        t.use("hand", name)
        settle(t)
        t.choose(next(k for k in t.options if k.startswith("card:")))
        if "confirm-cards" in t.options:
            t.choose("confirm-cards")
        assert t.seat == 3 - first and t.request["kind"] == "RevealCards"
        t.choose("confirm-cards")
        assert t.seat == first and list(t.options.values()) == ["置于手上", "置入坟墓场"]
        before = t.own["handCount"]
        t.choose("choice:1" if first == 1 else "choice:0")
        settle(t)
        assert priority(t) and not t.view["stackCount"]
        assert t.own["handCount"] == before + int(first == 2)
        assert t.own["graveyard"] == (["Memnite", name] if first == 1 else [name])


def hinder(first):
    with scene(first, "Hinder") as t:
        # Keep the unique opposing creature through both cleanup steps.
        for _ in range(160):
            if t.view["phase"] == "MAIN1" and t.view["turn"] == 6 and t.seat != first:
                break
            if t.request["kind"] == "InputSelectCardsFromList" and "ok" not in t.options:
                t.choose(next(k for k, label in t.options.items() if label == "海岛"))
            elif (t.seat == first and t.view["phase"] == "MAIN1"
                  and t.view["turn"] > 2 * len(t.own["battlefield"])):
                t.use("hand", "Island")
            else:
                t.choose("ok")
        play_other(t, "Ornithopter")
        t.forward(lambda: t.seat == first)
        t.use("hand", "Hinder")
        t.choose(next(k for k in t.options if k.startswith("stack:")))
        settle(t)
        assert t.seat == first and list(t.options.values()) == ["置于牌库顶", "置于牌库底"]
        t.choose("choice:0" if first == 1 else "choice:1")
        settle(t)
        assert "Hinder" in t.own["graveyard"] and not t.opp["battlefield"]
        t.forward(lambda: t.seat != first and t.view["turn"] == 8 and t.view["phase"] == "MAIN1")
        hand = t.frame["views"][2-first]["players"][2-first]["hand"]
        assert any(c["name"] == "Ornithopter" for c in hand) == (first == 1)


def run():
    for args in ((1, "Tainted Adversary", "Swamp", 5, "{2}{B}", 3),
                 (2, "Primal Adversary", "Forest", 5, "{1}{G}", 5),
                 (1, "Intrepid Adversary", "Plains", 4, "{1}{W}", 4),
                 (2, "Bloodthirsty Adversary", "Mountain", 5, "{2}{R}", 3)):
        other_adversary(*args)
    print("SA related adversary payments passed", flush=True)
    for first in (1, 2):
        chosen_color(first)
        guidance(first)
        hinder(first)
        for name in (HOGAN, POWER):
            for bottom in (False, True):
                destination(first, name, bottom)
        for args in ((3, 0, 0), (4, 0, 0), (4, 1, 1), (5, 1, 0), (6, 2, 2)):
            spectral(first, *args)
        for args in ((0, 0, "C"), (1, 0, "C"), (1, 1, "R"), (2, 3, "R"), (2, 3, "G")):
            cenote(first, *args)
        print("SA entry choices passed, first seat", first, flush=True)


if __name__ == "__main__":
    run()
