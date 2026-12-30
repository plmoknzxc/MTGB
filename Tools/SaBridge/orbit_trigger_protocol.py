"""Check the cast, stack identity, and independently visible result at both seats."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve

# Memnite is a legal target for both creature and artifact Auras.
_HOST = {11216, 11250, 11287, 11348, 11411, 11429, 11432, 11450, 11515,
         11547, 11554, 11645, 11657, 11669, 11730, 11749, 11853, 11961,
         11964, 11987, 12006, 12014}
_AURAS = (_HOST - {11287, 11657}) | {11332, 11746}


def check(name, spec):
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = {11691: "Fecundity", 11746: "Glorious Anthem"}.get(i)
    if i in _HOST:
        helper = "Memnite"
    pool = {name: 12, land: 48} if helper is None else {name: 12, helper: 12, land: 36}
    with table(pool, 1, life=45) as t:
        turn = 1
        if helper:
            colors = _mana(next(c for c in t.own["hand"] if c["name"] == helper))
            for color in colors:
                main(t, turn)
                t.use("hand", land)
                turn += 2
            pay(t, colors)
            _resolve(t, helper, t.use("hand", helper))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(dict(face, manaCost=face["manaCost"].replace("{X}", "{2}")))
        if i == 11900:
            costs += ["G", "G"]
        for color in costs:
            main(t, turn)
            t.use("hand", land)
            turn += 2
        pay(t, costs)
        card = t.use("hand", name)
        assert card["printingKey"] == face["printingKey"]
        if "{X}" in card["manaCost"]:
            t.choose(next(k for k, v in t.options.items() if v == "2"))
        seen = False
        for _ in range(64):
            if any(item["source"]["name"] == name for item in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["source"]["printingKey"] == face["printingKey"]
                               for s in view["stackItems"])
                seen = True
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert seen and len(t.frame["views"]) == 2
                for view in t.frame["views"]:
                    body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
                    assert body["printingKey"] == face["printingKey"] and body["id"] != card["id"]
                    if i in _AURAS:
                        assert body["attachedToKind"] == "card"
                        host = next(c for c in view["players"][0]["battlefield"]
                                    if c["id"] == body["attachedToId"])
                        assert host["name"] == (helper or land)
                return
            if i == 11691 and t.request["kind"] != "InputPassPriority":
                host = next(c for c in t.own["battlefield"] if c["name"] == helper)
                key = f'card:{host["id"]}'
                if key in t.options and "confirm-cards" not in t.options:
                    t.choose(key)
                    continue
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
