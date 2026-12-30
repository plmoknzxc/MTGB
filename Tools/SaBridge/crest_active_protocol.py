"""Verify the active cohort's printed cards, stack and entry on both seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main
from wave_protocol import _mana, _resolve
from pipeline_smoke import pay


def check(name, spec):
    assert spec["lane"] == "active"
    # The Atoll needs an untapped Island and the Caldera a non-Lair land.
    land = "Island" if name == "Coral Atoll" else "Mana Confluence"
    if name == "Riveteers Overlook":
        land = "Forest"
    with table({name: 12, "Memnite": 12, land: 36}, 1, life=90) as t:
        _resolve(t, "Memnite", t.use("hand", "Memnite"))
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        if name in {"Coral Atoll", "Darigaaz's Caldera"}:
            t.use("hand", land)
            _main(t, 3)
        if not hand["land"]:
            colors = _mana(hand)
            for j in range(len(colors)):
                _main(t, 1 + 2*j)
                t.use("hand", land)
            pay(t, colors)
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
                if name == "Riveteers Overlook":
                    assert name in t.own["graveyard"] and t.own["life"] == 91
                    assert permanent(t.own, "Forest")["tapped"]
                else:
                    assert permanent(t.own, name)["printingKey"] == hand["printingKey"]
                return
            if name == "Riveteers Overlook" and t.request["kind"] == "InputSelectCardsFromList":
                option = next((o["id"] for o in t.request["options"] if o["id"].startswith("card:")), None)
                if option and not any(o.get("selected") for o in t.request["options"]):
                    t.choose(option)
                    continue
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))
