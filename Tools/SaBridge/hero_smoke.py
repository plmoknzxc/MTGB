"""Play Teferi's delayed trigger, tuck and persistent emblem through both seats."""
from counter_smoke import main, cast_from_hand
from land_smoke import table, KEYS
from static_smoke import permanent

HERO = "Teferi, Hero of Dominaria"
POOL = {"Tundra": 40, HERO: 20}


def cast(t):
    for turn in range(1, 10):
        main(t, turn)
        cast_from_hand(t, "Tundra" if turn % 2 else "Island")
    cast_from_hand(t, HERO)
    t.forward(lambda: not t.view["stackCount"])
    return permanent(t.own, HERO)


def ability(t, index):
    w = t.use("battlefield", HERO)
    assert t.request["sourceCard"] == w and t.request["message"] == "getAbilityToPlay"
    assert ("choice:2" in t.options) == (w["loyalty"] >= 8)
    t.choose(f"choice:{index}")


def verify(first):
    with table(POOL, first) as t:
        w = cast(t)
        ability(t, 1)
        key = "card:"+str(w["id"])
        assert t.request["minCount"] == 1 and set(t.options) == {key, "cancel"}
        assert "非地" in t.request["abilityText"]
        t.choose("cancel")
        ability(t, 1)
        t.choose(key)
        assert "第三张" in t.view["stackItems"][0]["description"]
        t.forward(lambda: not t.view["stackCount"])
        assert all(c["land"] for c in t.own["battlefield"])
        assert not t.own["emblems"]

    with table(POOL, first) as t:
        w = cast(t)
        ability(t, 0)
        t.forward(lambda: t.view["stackCount"] and t.view["stackItems"][0]["kind"] == "trigger")
        assert "重置" in t.view["stackItems"][0]["description"]
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.request["minCount"] == 0 and t.request["maxCount"] == 2
        picks = [o for o in t.request["options"] if o.get("card")]
        assert len(picks) == 5 and all(o["card"]["tapped"] for o in picks)
        for o in picks[:2]:
            t.choose(o["id"])
        t.choose(picks[2]["id"], reject=True)
        t.choose("ok")
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 3
        for turn in (11, 13, 15):
            main(t, turn)
            ability(t, 0)
        main(t, 17)
        ability(t, 2)
        assert "徽记" in t.view["stackItems"][0]["description"]
        t.forward(lambda: not t.view["stackCount"])
        assert all(c["land"] for c in t.own["battlefield"])
        marker, = t.own["emblems"]
        assert marker["emblem"] and marker["effectSourcePrintingKey"] == KEYS[HERO]
        assert not t.opp["emblems"]
        for count in (1, 2):
            t.forward(lambda: t.request["kind"] == "InputSelectTargets")
            assert t.request["sourceCard"] == marker and "放逐" in t.request["abilityText"]
            assert set(t.options) == {"card:"+str(c["id"]) for c in t.opp["battlefield"]}
            t.choose(next(iter(t.options)))
            entry, = t.view["stackItems"]
            assert entry["source"] == marker and entry["kind"] == "trigger"
            t.forward(lambda: not t.view["stackCount"])
            assert t.opp["exileCount"] == count


if __name__ == "__main__":
    for seat in (1, 2):
        verify(seat)
    print("Teferi, Hero of Dominaria: both seats passed")
