"""Check optional activation, target, cost, priority and resolution over both seats."""
from activated_smoke import key
from counter_smoke import cast_from_hand
from land_smoke import table
from static_smoke import main, permanent

CLAWS = "Claws of Gix"
BOMB = "Goblin Bombardment"
THOPTER = "Ornithopter"


def payment(t, source, candidates, text):
    r = t.request
    assert r["kind"] == "InputSelectCardsFromList" and r["seat"] == t.first
    assert r["sourceCard"] == source and r["sourceCardId"] == source["id"]
    assert text in r["message"] and r["minCount"] == r["maxCount"] == r["remainingCount"] == 1
    assert set(t.options) == {key(c) for c in candidates} | {"cancel"}
    assert {o["id"]: o["card"] for o in r["options"] if "card" in o} == {key(c): c for c in candidates}
    t.choose("ok", reject=True)
    t.choose("card:999999", reject=True)


def claws(first, victim):
    with table({"Forest": 30, CLAWS: 30}, first) as t:
        land = t.use("hand", "Forest")
        t.use("hand", CLAWS)
        main(t, 1)
        before = t.view["players"]
        source = t.use("battlefield", CLAWS)
        payment(t, source, t.own["battlefield"], "{1}，牺牲一个永久物")
        old = t.request["requestId"]
        pick = key(permanent(t.own, victim))
        t.choose(pick)
        assert t.request["selectedCount"] == 1 and t.request["remainingCount"] == 0
        assert t.view["players"] == before
        t.choose(pick)
        assert t.request["selectedCount"] == 0
        t.choose("cancel")
        assert t.view["players"] == before and t.request["kind"] == "InputPassPriority"
        t.use("battlefield", CLAWS)
        t.choose(pick, stale=old, reject=True)
        t.choose(pick)
        t.choose("ok")
        assert t.own["graveyard"] == [victim] and t.own["life"] == 20
        assert len(t.own["battlefield"]) == 1 and not any(t.own["manaPool"])
        if victim == CLAWS:
            assert permanent(t.own, land["name"])["tapped"]
        for v in t.frame["views"]:
            ability, = v["stackItems"]
            assert ability["source"]["id"] == source["id"] and ability["description"] == "你获得1点生命。"
        main(t, 1)
        assert t.own["life"] == 21 and key(source) not in t.options


def munitions(first):
    weapons = "Weapons Manufacturing"
    rule = "当此衍生物离开战场时，它对任意一个目标造成2点伤害。"
    with table({"Mountain": 33, weapons: 13, CLAWS: 14}, first, seed=818 + first) as t:
        t.use("hand", "Mountain")
        main(t, 3)
        t.use("hand", "Mountain")
        t.use("hand", weapons)
        main(t, 3)
        t.use("hand", CLAWS)
        main(t, 5)
        token = permanent(t.own, "Munitions")
        t.use("battlefield", CLAWS)
        t.choose(key(token))
        t.choose("ok")
        assert t.seat == first and t.request["kind"] == "InputSelectTargets"
        assert t.request["sourceCardId"] == t.request["sourceCard"]["id"] == token["id"]
        assert t.request["abilityText"] == rule
        assert set(t.options) == {"player:1", "player:2"}
        assert all(c["id"] != token["id"] for c in t.own["battlefield"])
        t.choose("cancel", reject=True)
        t.choose(key(token), reject=True)
        t.choose(f"player:{3-first}")
        for view in t.frame["views"]:
            trigger, gain = view["stackItems"]
            assert trigger["kind"] == "trigger" and trigger["description"] == rule
            assert trigger["source"]["id"] == token["id"]
            assert trigger["targets"][0]["playerSeat"] == 3-first
            assert gain["source"]["name"] == CLAWS
        t.forward(lambda: t.view["stackCount"] == 1)
        assert (t.opp["life"], t.own["life"]) == (18, 20)
        main(t, 5)
        assert (t.opp["life"], t.own["life"]) == (18, 21)


def simultaneous_munitions(first):
    from delve_smoke import submit

    weapons = "Weapons Manufacturing"
    rule = "当此衍生物离开战场时，它对任意一个目标造成2点伤害。"
    with table({"Mountain": 22, weapons: 10, CLAWS: 18, "Meltdown": 10},
               first, seed={1: 837, 2: 820}[first]) as t:
        t.use("hand", "Mountain")
        main(t, 3)
        t.use("hand", "Mountain")
        t.use("hand", weapons)
        main(t, 5)
        for _ in range(2):
            t.use("hand", CLAWS)
            main(t, 5)
        tokens = {c["id"] for c in t.own["battlefield"] if c["name"] == "Munitions"}
        assert len(tokens) == 2
        t.use("hand", "Meltdown")
        t.choose("choice:0")
        t.forward(lambda: t.request["kind"] == "OrderAbilities")
        assert t.seat == first
        assert all(c["id"] not in tokens for c in t.own["battlefield"])
        tiles = [o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
        assert {a["source"]["id"] for a in tiles} == tokens
        assert all(a["description"] == rule and a["source"]["name"] == "Munitions" for a in tiles)
        submit(t, [1, 1], reject=True)
        submit(t, [2, 1])
        for tile in tiles:
            assert t.request["kind"] == "InputSelectTargets"
            assert t.request["sourceCardId"] == tile["source"]["id"]
            assert t.request["abilityText"] == rule
            t.choose(f"player:{3-first}")
        for view in t.frame["views"]:
            assert [x["source"]["id"] for x in view["stackItems"]] == [
                a["source"]["id"] for a in reversed(tiles)]
        t.forward(lambda: t.view["stackCount"] == 1)
        assert t.opp["life"] == 18
        main(t, 5)
        assert t.opp["life"] == 16


def meteorite():
    # A token can also still be present when the trigger asks for a target.
    roxanne = "Roxanne, Starfall Savant"
    with table({"Forest": 24, "Mountain": 24, roxanne: 12}, 1) as t:
        for turn in range(1, 10, 2):
            main(t, turn)
            t.use("hand", next(c["name"] for c in t.own["hand"] if c["name"] != roxanne))
        t.use("hand", roxanne)
        t.forward(lambda: t.request["kind"] == "InputSelectTargets")
        assert t.request["sourceCardId"] == permanent(t.own, "Meteorite")["id"]
        rule = "当此衍生物进战场时，它对任意一个目标造成2点伤害。"
        assert t.request["abilityText"] == rule
        t.choose("player:2")
        assert t.view["stackItems"][0]["description"] == rule
        main(t, 9)
        assert t.opp["life"] == 18


def ai_munitions():
    pool = {"Mountain": 32, "Weapons Manufacturing": 14, CLAWS: 14}
    with table({"Mountain": 36, "Shatter": 24}, 1, opponent=pool, ai=True, seed=820) as t:
        for turn in range(1, 10, 2):
            main(t, turn)
            if any(c["name"] == "Mountain" for c in t.own["hand"]):
                t.use("hand", "Mountain")
        token = permanent(t.opp, "Munitions")
        t.use("hand", "Shatter")
        t.choose(key(token))
        t.choose("ok")
        trigger, gain, removal = t.view["stackItems"]
        assert trigger["source"]["id"] == token["id"]
        assert trigger["targets"][0]["playerSeat"] == 1
        assert gain["source"]["name"] == CLAWS
        assert removal["source"]["name"] == "Shatter" and removal["targets"][0]["leftZone"]
        main(t, 9)
        assert (t.own["life"], t.opp["life"]) == (18, 21)


def bombard(first, stifle):
    with table({"Mountain": 24, BOMB: 16, THOPTER: 20}, first,
               opponent={"Island": 30, "Stifle": 30}) as t:
        t.use("hand", "Mountain")
        for _ in range(2):
            t.use("hand", THOPTER)
            main(t, 1)
        t.forward(lambda: t.view["turn"] == 2 and t.view["phase"] == "MAIN1" and t.seat != first)
        cast_from_hand(t, "Island")
        main(t, 3)
        t.use("hand", "Mountain")
        t.use("hand", BOMB)
        main(t, 3)
        pair = [c for c in t.own["battlefield"] if c["name"] == THOPTER]
        assert len(pair) == 2
        before = t.view["players"]
        source = t.use("battlefield", BOMB)
        assert t.request["kind"] == "InputSelectTargets" and "牺牲一个生物" in t.request["abilityText"]
        t.choose(f"player:{3-first}")
        payment(t, source, pair, "牺牲一个生物")
        t.choose(key(source), reject=True)
        t.choose("cancel")
        assert t.view["players"] == before
        t.use("battlefield", BOMB)
        t.choose(f"player:{3-first}")
        t.choose(key(pair[1]))
        t.choose("ok")
        assert permanent(t.own, THOPTER)["id"] == pair[0]["id"]
        assert t.own["graveyard"] == [THOPTER] and t.opp["life"] == 20
        t.forward(lambda: t.seat != first)
        item, = t.view["stackItems"]
        assert item["source"]["id"] == source["id"] and item["targets"][0]["playerSeat"] == 3-first
        if stifle:
            cast_from_hand(t, "Stifle")
            t.choose("stack:" + str(item["id"]))
        main(t, 3)
        assert t.opp["life"] == (20 if stifle else 19) and t.own["graveyard"] == [THOPTER]
        # It is legal to target the same creature paid as the cost. It leaves
        # the battlefield before resolution, and no second target is inferred.
        t.use("battlefield", BOMB)
        t.choose(key(pair[0]))
        t.choose(key(pair[0]))
        t.choose("ok")
        assert t.view["stackItems"][0]["targets"][0]["leftZone"]
        main(t, 3)
        assert t.own["graveyard"] == [THOPTER, THOPTER] and key(source) not in t.options
        assert t.opp["life"] == (20 if stifle else 19)


if __name__ == "__main__":
    meteorite()
    ai_munitions()
    for seat in (1, 2):
        munitions(seat)
        simultaneous_munitions(seat)
        claws(seat, CLAWS)
        claws(seat, "Forest")
        bombard(seat, True)
        bombard(seat, False)
    print("PASS Munitions and Meteorite triggers, sacrifice, cancellation, exact payment, target loss and countered ability")
