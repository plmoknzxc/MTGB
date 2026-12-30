"""Replay printed permanents in the two-seat worker and check both battlefield views."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    i = spec["fixture"]
    land = "Mana Confluence"
    with table({name: 12, land: 48}, 1, life=45) as t:
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        cost = _mana(face)
        for j in range(len(cost)):
            main(t, 1 + 2*j)
            t.use("hand", land)
        pay(t, cost)
        before = t.own["life"]
        card = t.use("hand", name)
        assert card["printingKey"] == face["printingKey"]
        _resolve(t, name, card)
        life_change = {11012: -2, 11048: -4, 11071: 5, 11120: 2}
        for view in t.frame["views"]:
            player = view["players"][0]
            body = next(c for c in player["battlefield"] if c["name"] == name)
            assert body["printingKey"] == card["printingKey"] and body["id"] != card["id"]
            assert player["life"] == before + life_change.get(i, 0), name
