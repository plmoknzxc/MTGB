"""Replay trigger sources over both seats of the SA line protocol."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay

    assert spec["lane"] == "turn"
    seq = spec["fixture"]
    land = "Mana Confluence"
    pool = {name: 12, land: 48}
    if seq == 2184:
        pool = {name: 12, "Wastes": 12, land: 36}
    support = seq in (2000, 2001, 2002, 2040, 2130, 2216, 2261)
    with table(pool, 1, life=40, opponent={"Memnite": 60} if support else None) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        colors = _mana(card)
        for i, symbol in enumerate(colors):
            main(t, 1 + i * 2)
            t.use("hand", "Wastes" if symbol == "C" else land)
        if support:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 * len(colors)
                      and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            if seq == 2261:
                t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
            else:
                main(t, 1 + 2 * len(colors))
                assert any(c["name"] == "Memnite" for c in t.opp["battlefield"])
        pay(t, [c for c in colors if c != "C"])
        played = t.use("hand", name)
        assert played["printingKey"] == KEYS[name]
        if seq == 2250:
            for view in t.frame["views"]:
                assert any(i["kind"] == "spell" and i["source"]["printingKey"] == KEYS[name]
                           for i in view["stackItems"])
            for _ in range(20):
                if t.request["kind"] == "RevealCards":
                    break
                _advance(t)
            assert t.seat == 1 and t.request["kind"] == "RevealCards"
            revealed = t.request["previewCards"]
            hand = t.frame["views"][1]["players"][1]["hand"]
            assert len(hand) > 0 and [c["id"] for c in revealed] == [c["id"] for c in hand]
            assert not t.opp["hand"]
            t.choose("confirm-cards")
            assert not t.view["stackCount"] and t.request["kind"] == "InputPassPriority"
            assert any(c["printingKey"] == KEYS[name] for c in t.own["battlefield"])
        else:
            _resolve(t, name, played)
        if seq in (2000, 2001):
            assert not t.opp["battlefield"]
        elif seq in (2040, 2216, 2261):
            assert "Memnite" in t.opp["graveyard"]
        elif seq == 2002:
            assert t.opp["battlefield"][0]["tapped"]

