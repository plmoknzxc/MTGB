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
    with table(pool, 1, life=90) as t:
        _resolve(t, body, t.use("hand", body))
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        if not hand["land"]:
            colors = _mana({**hand, "manaCost": hand["manaCost"].replace("{X}","{2}")})
            colors.extend(_KICK.get(name, ""))
            for j in range(len(colors)):
                _main(t, 1 + 2 * j)
                t.use("hand", land)
            pay(t, colors)
        t.use("hand", name)
        if name in _KICK:
            t.choose(next(k for k,v in t.options.items() if "增幅" in v))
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
                for view in t.frame["views"]:
                    source = permanent(view["players"][0], name)
                    assert source["printingKey"] == hand["printingKey"]
                    if name in ("Urborg Skeleton", "Viashino Branchrider"):
                        expected = 1 if name == "Urborg Skeleton" else 2
                        assert [(c["kind"], c["count"]) for c in source["counters"]] == [("P1P1", expected)]
                    if name == "Skyclave Relic":
                        copies = [c for c in view["players"][0]["battlefield"] if c["name"] == name]
                        assert len(copies) == 3 and sum(c["tapped"] for c in copies) == 2
                        assert all(c["printingKey"] == hand["printingKey"] for c in copies)
                if name in _STORAGE:
                    _withdraw(t, name)
                return
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))


_KICK = {"Urborg Skeleton": "GGG", "Viashino Branchrider": "GGG", "Skyclave Relic": "GGG"}


_STORAGE = {
    "Fountain of Cho": "W", "Mage-Ring Network": "C", "Mercadian Bazaar": "R",
    "Rushwood Grove": "G", "Saprazzan Cove": "U", "Subterranean Hangar": "B",
    "Calciform Pools": "WU", "Dreadship Reef": "UB", "Fungal Reaches": "RG",
    "Molten Slagheap": "BR", "Saltcrusted Steppe": "GW",
}


def _withdraw(t, name):
    colors = _STORAGE[name]
    # Add two counters on consecutive turns. Pay from a separate land to
    # isolate the withdrawal from automatic mana payments.
    for turn in (3, 5):
        _main(t, turn)
        if turn == 3:
            t.use("hand", "Mana Confluence")
        if len(colors) == 2 or name == "Mage-Ring Network":
            pay(t, ["G"])
        t.use("battlefield", name)
        t.choose("choice:0")
        t.forward(lambda: t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])
    _main(t, 7)
    if len(colors) == 2:
        pay(t, ["G"])
    t.use("battlefield", name)
    if len(colors) == 2:
        key = next(k for k,v in t.options.items() if v.startswith("任意颜色组合"))
    else:
        key = "choice:2" if name == "Mage-Ring Network" else "choice:1"
    t.choose(key)
    assert set(t.options) == {"choice:0", "choice:1", "choice:2"}, t.options
    t.choose("choice:3", reject=True)
    t.choose("choice:2")
    if len(colors) == 2:
        t.choose("choice:0")
        t.choose("choice:1")
        t.choose("confirm-amount")
    assert t.request["kind"] == "InputPassPriority"
    expected = [colors.count(c) * (2 if len(colors) == 1 else 1) for c in "WUBRGC"]
    assert t.own["manaPool"] == expected, (name, t.own["manaPool"])
