"""Resolve each printed permanent and verify its identity on both seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main
from wave_protocol import _mana, _resolve
from pipeline_smoke import pay


def check(name, spec):
    assert spec["lane"] == "active"
    land = "Mana Confluence"
    with table({name: 12, "Memnite": 12, land: 36}, 1, life=90) as t:
        _resolve(t, "Memnite", t.use("hand", "Memnite"))
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        if not hand["land"]:
            colors = _mana(hand)
            for j in range(len(colors)):
                _main(t, 1 + 2 * j)
                t.use("hand", land)
            pay(t, colors)
        if name == "Rustic Clachan":
            for turn in (1, 3):
                _main(t, turn)
                t.use("hand", land)
            _main(t, 5)
            t.use("hand", name)
            assert any(label.startswith("补强") for label in t.options.values()), t.options
            t.choose(next(key for key, label in t.options.items() if label == "打出地牌"))
        else:
            t.use("hand", name)
        seen = False
        for _ in range(64):
            if any(x["source"]["name"] == name for x in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(x["source"]["printingKey"] == hand["printingKey"]
                               for x in view["stackItems"])
                seen = True
            elif not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert seen or hand["land"]
                for view in t.frame["views"]:
                    assert permanent(view["players"][0], name)["printingKey"] == hand["printingKey"]
                if name == "Pearl Shard":
                    _main(t, 7)
                    t.use("battlefield", name)
                    old = t.request["requestId"]
                    assert t.options["choice:0"].startswith("{3}，{T}：")
                    assert t.options["choice:1"].startswith("{W}，{T}：")
                    t.choose("cancel")
                    t.use("battlefield", name)
                    t.choose("choice:0", stale=old, reject=True)
                    t.choose("choice:1")
                    t.choose("player:2")
                    assert t.view["stackCount"] == 1
                    assert permanent(t.own, name)["tapped"]
                    assert sum(c["tapped"] for c in t.own["battlefield"] if c["name"] == land) == 1
                    t.forward(lambda: not t.view["stackCount"])
                return
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))
