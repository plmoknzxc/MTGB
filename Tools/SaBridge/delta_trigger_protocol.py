"""Verify the trigger permanent's cost, stack and battlefield across both seats."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = i in (8779, 8870, 8886, 8905, 8918, 8919)
    pool = {name: 12, land: 48}
    if helper:
        pool = {name: 12, "Memnite": 12, land: 36}
    with table(pool, 1, life=45) as t:
        if helper:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(dict(face, manaCost=face["manaCost"].replace("{X}", "{2}")))
        for j in range(len(costs)):
            main(t, 1 + 2*j)
            t.use("hand", land)
        pay(t, costs)
        card = t.use("hand", name)
        assert card["printingKey"] == face["printingKey"]
        if "{X}" in card["manaCost"]:
            t.choose(next(k for k, v in t.options.items() if v == "2"))
        _resolve(t, name, card)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == face["printingKey"] and body["id"] != card["id"]
