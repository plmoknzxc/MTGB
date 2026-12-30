"""Verify the active cohort's printed cards, stack and entry on both seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main
from wave_protocol import _mana, _resolve
from pipeline_smoke import pay


def check(name, spec):
    assert spec["lane"] == "active"
    # Return a non-Lair land on entry.
    land = "Island" if name == "Treva's Ruins" else "Mana Confluence"
    if name in {"Brokers Hideout", "Uktabi Wildcats"}:
        land = "Forest"
    ally = "Raging Goblin" if name == "Lightning Crafter" else "Memnite"
    # The deck builder now sends the two colours of every copy on startup.
    notes = {"spires": "UR" * 12} if name == "Cryptic Spires" else {}
    with table({name: 12, ally: 12, land: 36}, 1, life=90, **notes) as t:
        if ally == "Raging Goblin":
            t.use("hand", land)
            pay(t, ["R"])
        _resolve(t, ally, t.use("hand", ally))
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        if name == "Treva's Ruins":
            t.use("hand", land)
            _main(t, 3)
        if not hand["land"]:
            colors = _mana(hand)
            for j in range(len(colors)):
                _main(t, (3 if ally == "Raging Goblin" else 1) + 2 * j)
                t.use("hand", land)
            if land == "Forest":
                for _ in colors:
                    t.use("battlefield", land)
            else:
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
                if name == "Brokers Hideout":
                    assert name in t.own["graveyard"] and t.own["life"] == 91
                    assert permanent(t.own, "Forest")["tapped"]
                else:
                    assert permanent(t.own, name)["printingKey"] == hand["printingKey"]
                if name == "Wizard's Rockets":
                    _filter_mana(t, name)
                return
            if name in {"Brokers Hideout", "Lightning Crafter"} and t.request["kind"] == "InputSelectCardsFromList":
                option = next((o["id"] for o in t.request["options"] if o["id"].startswith("card:")), None)
                if option and not any(o.get("selected") for o in t.request["options"]):
                    t.choose(option)
                    continue
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))


def _filter_mana(t, name):
    for turn in (3, 5):
        _main(t, turn)
        t.use("hand", "Mana Confluence")
    t.use("battlefield", name)
    t.choose(next(k for k, label in t.options.items() if label.startswith("任意颜色组合")))
    assert {v for v in t.options.values()} == {f"X = {n}" for n in range(4)}, t.options
    t.choose("choice:4", reject=True)
    hand = len(t.own["hand"])
    t.choose("choice:3")
    assert name in t.own["graveyard"]
    t.choose("choice:1")
    t.choose("reset-amount")
    for i in (0, 2, 4):
        t.choose(f"choice:{i}")
    t.choose("confirm-amount")
    assert t.own["manaPool"] == [1, 0, 1, 0, 1, 0]
    assert t.view["stackCount"] == 1
    for _ in range(8):
        if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            assert len(t.own["hand"]) == hand + 1
            return
        _next(t)
    raise AssertionError((name, t.request["kind"], t.options))
