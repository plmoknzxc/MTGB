"""Actual two-seat actions for suspended spells and Evermind's splice."""
from land_smoke import KEYS, table
from static_smoke import main


def _splice(name):
    from pipeline_smoke import pay

    ritual = "Desperate Ritual"
    with table({name: 12, ritual: 12, "Mana Confluence": 36}, 1, life=40) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", "Mana Confluence")
        pay(t, "URGG")
        draw = next(c for c in t.own["hand"] if c["name"] == name)
        key = "card:" + str(draw["id"])
        assert key not in t.options
        t.use("hand", ritual)
        assert "通联古咒" in t.request["message"] and "{1}{U}" in t.request["message"]
        t.choose(key)
        t.choose("cancel")
        assert not t.view["stackCount"]
        before = t.own
        t.use("hand", ritual)
        t.choose(key)
        t.choose("ok")
        assert t.seat == 2 and key not in t.options
        assert "通联古咒" in t.request["message"]
        t.choose("confirm-cards")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[ritual]
        main(t, turn)
        assert t.own["manaPool"] == [0, 0, 0, 3, 0, 0]
        assert t.own["libraryCount"] == before["libraryCount"] - 1
        assert t.own["handCount"] == before["handCount"]
        assert any(c["id"] == draw["id"] and c["printingKey"] == KEYS[name]
                   for c in t.own["hand"])


def check(name, spec):
    if name == "Evermind":
        return _splice(name)
    wheel = name == "Wheel of Fate"
    assert wheel or name == "Ancestral Vision"
    land = "Mountain" if wheel else "Island"
    for accept in (False, True):
        with table({name: 12, land: 48}, 1, life=40) as t:
            for turn in ((1, 3) if wheel else (1,)):
                main(t, turn)
                t.use("hand", land)
            t.use("hand", name)
            assert "延缓 4" in t.options["choice:0"]
            t.choose("cancel")
            assert not t.own["exileCards"]
            t.use("hand", name)
            t.choose("choice:0")
            assert not t.view["stackCount"]
            for step in range(1, 5):
                t.forward(lambda: t.view["stackCount"])
                assert t.view["turn"] == turn + 2 * step
                for view in t.frame["views"]:
                    ex, = view["players"][0]["exileCards"]
                    assert ex["printingKey"] == KEYS[name]
                    assert ex["counters"][0]["count"] == 5 - step
                    trigger, = view["stackItems"]
                    assert trigger["kind"] == "trigger" and trigger["source"]["zone"] == "Exile"
                    assert "计时指示物" in trigger["description"]
                t.forward(lambda: not t.view["stackCount"] or "你可以施放" in t.view["stackItems"][0]["description"])
            t.forward(lambda: t.request["kind"] == "InputConfirm")
            assert t.seat == 1 and "延缓" in t.request["message"]
            if not accept:
                t.choose("no")
                main(t, turn + 8)
                ex, = t.own["exileCards"]
                assert not ex.get("counters") and ex["printingKey"] == KEYS[name]
                continue
            t.choose("yes")
            if not wheel:
                assert t.request["kind"] == "InputSelectTargets"
                assert {"player:1", "player:2"} <= t.options.keys()
                t.choose("player:1")
            for view in t.frame["views"]:
                spell, = view["stackItems"]
                assert spell["kind"] == "spell" and spell["castFrom"] == "Exile"
                assert spell["source"]["printingKey"] == KEYS[name]
            before = t.view["players"]
            t.forward(lambda: not t.view["stackCount"])
            assert not t.own["exileCards"] and name in t.own["graveyard"]
            for seat, (old, new) in enumerate(zip(before, t.view["players"])):
                draw = 7 if wheel else (0 if seat else 3)
                assert new["libraryCount"] == old["libraryCount"] - draw
                assert new["handCount"] == (7 if wheel else old["handCount"] + draw)
                if wheel:
                    assert len(new["graveyard"]) == len(old["graveyard"]) + old["handCount"] + (seat == 0)

