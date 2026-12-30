"""Check modal lands, face identity and both target zones over real SA seat views."""
from catalog import modal_land
from counter_smoke import cast_from_hand, main
from land_smoke import KEYS, table


PATH = "Riverglide Pathway"
LAVA = "Lavaglide Pathway"
SINK = "Sink into Stupor"
SPRINGS = "Soporific Springs"


def guard():
    script = ("Name:Riverglide Pathway\nManaCost:no cost\nTypes:Land\n"
              "A:AB$ Mana | Cost$ T | Produced$ U | SpellDescription$ Add {U}.\n"
              "AlternateMode:Modal\nOracle:{T}: Add {U}.\nALTERNATE\n"
              "Name:Lavaglide Pathway\nManaCost:no cost\nTypes:Land\n"
              "A:AB$ Mana | Cost$ T | Produced$ R | SpellDescription$ Add {R}.\n"
              "Oracle:{T}: Add {R}.")
    assert modal_land(script)[1:] == (LAVA, True, 0)
    for old, new in [("AlternateMode:Modal", "AlternateMode:Transform"),
                     ("Produced$ R", "Produced$ G"), ("Produced$ U", "Produced$ B"),
                     ("Types:Land", "Types:Land Cave"),
                     ("Oracle:{T}: Add {R}.", "Oracle:{T}: Add {G}."),
                     ("ALTERNATE", "ALTERNATE\nK:Flying"),
                     ("Name:Lavaglide Pathway", "Name:Riverglide Pathway")]:
        assert not modal_land(script.replace(old, new)), new


def face(card, name):
    front = PATH if name in (PATH, LAVA) else SINK
    assert card["printingKey"] == KEYS[front] and card["name"] == name, card
    assert card.get("backFace", False) == (name != front), card
    assert card["land"] == (name != SINK)
    assert card["manaCost"] == ("{1}{U}{U}" if name == SINK else "no cost")


def menu(t, card, names):
    r = t.request
    assert r["kind"] == "dialog" and r["sourceCardId"] == card["id"], r
    assert r["message"] == "getAbilityToPlay"
    assert r["sourceCard"]["printingKey"] == card["printingKey"]
    assert "cancel" in t.options
    choices = [o for o in r["options"] if o["id"] != "cancel"]
    assert [o["id"] for o in choices] == ["choice:0", "choice:1"]
    assert [o["castingFace"]["name"] for o in choices] == list(names), choices
    for opt in choices:
        c = opt["castingFace"]
        face(c, c["name"])
        assert c["id"] == card["id"]
        assert opt["faceKind"] == ("mdfc-back" if c.get("backFace") else "mdfc-front")
    return {o["castingFace"]["name"]: o["id"] for o in choices}


def tap_and_undo(t, name, color):
    before = t.own
    land = t.use("battlefield", name)
    face(land, name)
    assert t.own["manaPool"] == [int(c == color) for c in "WUBRGC"]
    assert t.own["battlefield"][0]["tapped"]
    t.choose("undo-mana")
    assert t.own == before and "undo-mana" not in t.options


def pathway(first, name):
    with table({PATH: 60}, first, opponent={"Island": 36, "Boomerang": 24}) as t:
        before = t.own
        card = t.use("hand", PATH)
        face(card, PATH)
        choices = menu(t, card, (PATH, LAVA))
        old = t.request["requestId"]
        t.choose("choice:99", reject=True)
        t.choose("cancel")
        assert t.own == before
        t.choose("card:" + str(card["id"]))
        t.choose(choices[name], reject=True, stale=old)
        t.choose(choices[name])
        land, = t.own["battlefield"]
        face(land, name)
        assert not land["tapped"] and not t.view["stackCount"]
        assert not any("card:" + str(c["id"]) in t.options for c in t.own["hand"])
        tap_and_undo(t, name, "U" if name == PATH else "R")
        if name == LAVA:
            for turn in (2, 4):
                main(t, turn)
                cast_from_hand(t, "Island")
            cast_from_hand(t, "Boomerang")
            t.choose("card:" + str(land["id"]))
            t.forward(lambda: not t.view["stackCount"])
            assert not t.own["battlefield"] and t.opp["graveyard"] == ["Boomerang"]
            assert len(t.own["hand"]) == 8
            for c in t.own["hand"]:
                face(c, PATH)


def springs(first, life, pay):
    with table({SINK: 60}, first, life) as t:
        card = t.use("hand", SINK)
        face(card, SINK)
        # No legal target or mana for the front. Playing the only legal face
        # goes straight to the optional life payment.
        if life >= 3:
            assert t.request["kind"] == "InputConfirm" and "3" in t.request["message"]
            assert t.seat == first and set(t.options) == {"yes", "no"}
            t.choose("yes" if pay else "no")
        assert t.own["life"] == life - (3 if pay else 0)
        if life == 3 and pay:
            assert t.frame["type"] == "ended" and t.frame["winnerSeat"] == 3 - first
            return
        land, = t.own["battlefield"]
        face(land, SPRINGS)
        assert land["tapped"] != pay
        if not pay:
            assert "card:" + str(land["id"]) not in t.options
            main(t, 3)
        tap_and_undo(t, SPRINGS, "U")


def bounce(first, stack):
    with table({"Island": 36, SINK: 24}, first, opponent={"Plains": 36, "Memnite": 24}) as t:
        for turn in range(1, 7):
            main(t, turn)
            cast_from_hand(t, "Island" if turn % 2 else "Plains")
            if turn == 2:
                cast_from_hand(t, "Memnite")
        permanent = next(c for c in t.opp["battlefield"] if c["name"] == "Memnite")
        field_key = "card:" + str(permanent["id"])
        if stack:
            cast_from_hand(t, "Memnite")
            t.forward(lambda: t.seat == first)
            original, = t.view["stackItems"]
            target = "stack:" + str(original["id"])
        else:
            main(t, 7)
            target = field_key
        start = t.own
        hand_count = t.opp["handCount"]
        for cancel in (True, False):
            card = t.use("hand", SINK)
            face(card, SINK)
            if not stack:
                choices = menu(t, card, (SINK, SPRINGS))
                t.choose(choices[SINK])
            r = t.request
            assert r["kind"] == "InputSelectTargets" and r["sourceCardId"] == card["id"]
            assert set(t.options) == {field_key, target, "cancel"}
            if cancel:
                land = next(c for c in t.opp["battlefield"] if c["land"])
                t.choose("card:" + str(land["id"]), reject=True)
                t.choose("cancel")
                assert t.own == start and t.view["stackCount"] == int(stack)
            else:
                t.choose(target)
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 3
        for view in t.frame["views"]:
            item = view["stackItems"][0]
            face(item["source"], SINK)
            assert item["controllerSeat"] == first and item["source"]["id"] == card["id"]
            aim, = item["targets"]
            if stack:
                assert aim["stackId"] == original["id"]
            else:
                assert aim["id"] == permanent["id"] and aim["ownerSeat"] == 3 - first
        t.forward(lambda: not t.view["stackCount"])
        assert t.opp["handCount"] == hand_count + 1 and not t.opp["graveyard"]
        assert [c["id"] for c in t.opp["battlefield"] if c["creature"]] == ([permanent["id"]] if stack else [])
        for view in t.frame["views"]:
            spell, = view["players"][first - 1]["graveyardCards"]
            face(spell, SINK)


def wish_from_sideboard(first):
    from static_smoke import main as empty_main

    name = "Brotherhood's End"
    with table({"Mountain": 50, "Wish": 10}, first, reserve={name: 1}, seed=820) as t:
        for turn in range(1, 12, 2):
            empty_main(t, turn)
            t.use("hand", "Mountain")
        source, = t.own["sideboardCards"]
        key = f"card:{source['id']}"
        t.choose(key, reject=True)
        t.use("hand", "Wish")
        empty_main(t, 11)
        for choice in ("cancel", "choice:0"):
            t.choose(key)
            assert t.request["sourceCard"] == source and source["zone"] == "Sideboard"
            assert not t.frame["views"][2-first]["players"][first-1]["sideboardCards"]
            assert set(t.options) == {"choice:0", "choice:1", "cancel"}
            t.choose(choice)
        t.choose("ok")
        empty_main(t, 11)
        assert t.own["graveyard"] == ["Wish", name]
        assert not t.own["sideboardCards"]


if __name__ == "__main__":
    guard()
    for seat in (1, 2):
        wish_from_sideboard(seat)
        for side in (PATH, LAVA):
            pathway(seat, side)
        for life, pay in ((20, True), (20, False), (2, False), (3, True)):
            springs(seat, life, pay)
        for on_stack in (False, True):
            bounce(seat, on_stack)
        print("PASS modal lands, life payment, mana undo, target zones and face reset", seat)
