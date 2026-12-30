"""Non-targeted land returns must never enter the private library picker."""
from counter_smoke import main
from land_smoke import table


LAND = "Azorius Chancery"
RULE = "将一块由你操控的地移回其拥有者手上。"


def enter(t, count):
    forest, = [c for c in t.own["battlefield"] if c["name"] == "Forest"]
    t.use("hand", LAND)
    for view in t.frame["views"]:
        item, = view["stackItems"]
        assert item["kind"] == "trigger" and not item.get("targets")
        assert view["stack"] == [RULE]
        assert item["source"]["name"] == LAND
    t.choose("ok")
    t.choose("ok")
    req = t.request
    assert req["kind"] == "InputSelectCardsFromList" and req["message"] == RULE
    assert req["sourceCard"]["tapped"] and req["sourceCard"]["name"] == LAND
    assert req["minCount"] == req["maxCount"] == 1 and not req.get("selectionPurpose")
    assert len(req["options"]) == count and "ok" not in t.options and "cancel" not in t.options
    assert all(o["card"]["zone"] == "Battlefield" for o in req["options"])
    assert {o["card"]["id"] for o in req["options"]} == {c["id"] for c in t.own["battlefield"]}
    t.choose("ok", reject=True)
    t.choose("card:" + str(forest["id"]))
    t.choose("card:" + str(req["sourceCardId"]), reject=True)
    t.choose("ok")
    assert all(c["name"] == LAND for c in t.own["battlefield"])
    assert len(t.own["battlefield"]) == count - 1
    assert any(c["name"] == "Forest" for c in t.own["hand"])


def check(first):
    with table({"Forest": 20, "Mind Stone": 20, LAND: 20}, first) as t:
        t.use("hand", "Forest")
        main(t, 3)
        enter(t, 2)
        main(t, 5)
        before = t.own
        t.use("battlefield", LAND)
        assert t.own["manaPool"] == [1, 1, 0, 0, 0, 0]
        t.choose("undo-mana")
        assert t.own == before
        t.use("hand", "Forest")
        main(t, 7)
        enter(t, 3)
        main(t, 9)
        t.use("hand", "Mind Stone")
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 1
        assert not any(t.own["manaPool"]) and "undo-mana" not in t.options
    with table({LAND: 60}, first) as t:
        t.use("hand", LAND)
        t.choose("ok")
        t.choose("ok")
        assert not t.own["battlefield"] and len(t.own["hand"]) == 7
        assert not any(o.startswith("card:") for o in t.options)


if __name__ == "__main__":
    for seat in (1, 2):
        check(seat)
        print("PASS land return, two-mana tap, undo and automatic payment", seat)
