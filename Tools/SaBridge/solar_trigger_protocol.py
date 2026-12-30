"""Check the cast, stack identity, and independently visible result at both seats."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve

# Use a real host before the Aura is cast. The -4/-4 Aura needs a survivor.
_LANDS = {12050, 12165, 12634, 12635}
_HOST = {12159, 12163, 12164, 12213, 12217, 12235, 12239, 12248, 12251,
         12258, 12261, 12268, 12276, 12277, 12436, 12437, 12438, 12439,
         12444, 12540, 12641, 12646, 12672, 12673}
_AURAS = _HOST | _LANDS
_BARGAIN = {12472, 12473, 12474, 12604}


def check(name, spec):
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = None
    if i in _HOST:
        helper = "Gigantosaurus" if i == 12646 else "Memnite"
    elif i in _BARGAIN:
        helper = "Memnite"
    elif i == 12171:
        helper = "Avian Changeling"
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
        if i == 12593:
            costs += ["G", "W"] * 2
        for color in costs:
            main(t, turn)
            t.use("hand", land)
            turn += 2
        pay(t, costs)
        card = t.use("hand", name)
        assert card["printingKey"] == face["printingKey"]
        if "{X}" in card["manaCost"]:
            t.choose(next(k for k, v in t.options.items() if v == "2"))
        if i == 12593:
            t.choose(next(k for k, v in t.options.items() if "支付 2 次" in v))
        if i in _BARGAIN or i == 12171:
            cost = next(c for c in t.own["battlefield"] if c["name"] == helper)
            keyword = "加码" if i in _BARGAIN else "龙牌"
            t.choose(next(k for k, v in t.options.items() if keyword in v))
            assert "ok" not in t.options
            t.choose(f'card:{cost["id"]}')
            t.choose("ok")
            for view in t.frame["views"]:
                board = view["players"][0]
                assert any(c["id"] == cost["id"] for c in board["battlefield"]) == (i == 12171)
                if i in _BARGAIN:
                    assert helper in board["graveyard"]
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
            if helper and t.request["kind"] == "InputSelectTargets":
                host = next(c for c in t.own["battlefield"] if c["name"] == helper)
                key = f'card:{host["id"]}'
                if key in t.options and "confirm-cards" not in t.options:
                    t.choose(key)
                    continue
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
