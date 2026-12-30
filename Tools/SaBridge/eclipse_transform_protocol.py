"""Check both public seat views for real cast and play actions on transforming cards."""
from land_smoke import KEYS
import lunar_protocol


def check(name, row, spec):
    if (name != row["name"] or row["group"] != "transform" or row["faces"][0] != name
            or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])
            or KEYS[name] not in row["printings"]):
        raise ValueError("Mismatched transform fixture " + name)

    # All these cases share the trigger dispatcher. The front of each of
    # these sorceries goes to the graveyard on the first cast from hand.
    if name == "Mirrorhall Mimic":
        return _mimic(name)
    lane = "spell" if name in {"Esper Origins", "Startled Awake"} else "trigger"
    return lunar_protocol.check(name, dict(spec, lane=lane))


def _mimic(name):
    """Choose an actual model so the printed 0/0 survives as a copied Spirit."""
    from delta_static_protocol import colors
    from land_smoke import table
    from pipeline_smoke import pay
    from static_smoke import main
    from wave_protocol import _advance, _resolve

    helper, land = "Memnite", "Mana Confluence"
    with table({name: 12, helper: 12, land: 36}, 1, life=60) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        key = KEYS[name]
        assert card["printingKey"] == key
        cost = colors(card)
        for j in range(len(cost)):
            main(t, 2*j + 1)
            t.use("hand", land)
        _resolve(t, helper, t.use("hand", helper))
        model = next(c for c in t.own["battlefield"] if c["name"] == helper)
        pay(t, cost)
        t.use("hand", name)
        selected = seen = False
        for _ in range(28):
            if t.request["kind"] == "InputSelectCardsFromList" and not selected:
                t.choose("card:" + str(model["id"]))
                selected = True
                continue
            if any(s["kind"] == "spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    top, = [s["source"] for s in view["stackItems"] if s["kind"] == "spell"]
                    assert top["name"] == name and top["printingKey"] == key and not top.get("backFace")
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert selected
                for view in t.frame["views"]:
                    field = view["players"][0]["battlefield"]
                    copy, = [c for c in field if c["printingKey"] == key]
                    assert copy["id"] != model["id"]
                    assert copy["name"] == helper and (copy["power"], copy["toughness"]) == (1, 1)
                    assert "Spirit" in copy["currentType"]
                return
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
