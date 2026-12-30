"""Two-seat spell, target and first-resolution checks for batch 189 triggers."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    seq = spec["fixture"] - 3081
    land = "Mana Confluence"
    pool = {name: 12, land: 48}
    if seq == 8:
        pool = {name: 12, "Street Wraith": 12, land: 36}
    support = seq in (2, 7, 20, 26, 29, 30, 38, 44, 50, 51, 52, 63, 66, 79, 82)
    with table(pool, 1, life=40, opponent={"Memnite": 60} if support else None) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if seq == 8:
            t.use("hand", "Street Wraith")
            for _ in range(15):
                if "Street Wraith" in t.own["graveyard"] and not t.view["stackCount"]:
                    break
                _advance(t)
            assert "Street Wraith" in t.own["graveyard"]
        colors = _mana(card)
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", land)
        if support:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 * len(colors)
                      and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            main(t, 1 + 2 * len(colors))
            assert any(c["name"] == "Memnite" for c in t.opp["battlefield"])
        pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == KEYS[name]
        _resolve(t, name, played)
        if seq == 7:
            assert not t.opp["battlefield"]
        elif seq in (26, 63):
            assert any(c["name"] == "Memnite" for c in t.own["battlefield"])
        elif seq == 13:
            assert any(c["name"] == name and c["tapped"] for c in t.own["battlefield"])
