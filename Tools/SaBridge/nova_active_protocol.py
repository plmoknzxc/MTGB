"""Resolve each printed permanent and verify its identity on both seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main
from wave_protocol import _mana, _resolve
from pipeline_smoke import pay


def check(name, spec):
    assert spec["lane"] == "active"
    land = "Mana Confluence"
    body = "Memnite"
    pool = {name: 12, body: 12, land: 36}
    if name == "Earthquake Dragon":
        pool = {name: 10, land: 50}
    with table(pool, 1, life=90) as t:
        if body in pool:
            _resolve(t, body, t.use("hand", body))
        if name in ("Crosis's Catacombs", "Rith's Grove"):
            t.use("hand", land)
            _main(t, 3)
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        if not hand["land"]:
            colors = _mana({**hand, "manaCost": hand["manaCost"].replace("{X}","{2}")})
            for j in range(len(colors)):
                _main(t, 1 + 2 * j)
                t.use("hand", land)
            pay(t, colors)
        t.use("hand", name)
        if "{X}" in hand["manaCost"]:
            t.choose("choice:2")
        seen = False
        for _ in range(64):
            if any(x["source"]["name"] == name for x in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(x["source"]["printingKey"] == hand["printingKey"]
                               for x in view["stackItems"])
                seen = True
            elif not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert seen or hand["land"]
                if name == "Cavern Harpy":
                    assert any(c["printingKey"] == hand["printingKey"] and c["id"] != hand["id"]
                               for c in t.own["hand"])
                    assert all(not any(c["name"] == name for c in v["players"][0]["battlefield"])
                               for v in t.frame["views"])
                    return
                for view in t.frame["views"]:
                    assert permanent(view["players"][0], name)["printingKey"] == hand["printingKey"]
                return
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))
