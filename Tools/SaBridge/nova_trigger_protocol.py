"""Batch 198. Exercise casts in the public two-seat worker with legal Aura targets."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = {
        10164: "Avian Changeling", 9849: "Glorious Anthem", 9848: "Rumbling Baloth", 10128: "Rumbling Baloth",
    }.get(i, "Memnite")
    away = {9756: "Memnite", 10056: "Memnite", 9800: "Plains", 10124: "Swamp"}.get(i)
    pool = {name: 12, land: 48}
    if not away:
        with table(pool, 1, life=45) as t:
            face = next(c for c in t.own["hand"] if c["name"] == name)
            if "Aura" not in face["currentType"] and i not in (10164, 9774) or i in (9777, 9791, 9809, 9853, 9881):
                return cast(t, name, land)
        pool = {name: 12, helper: 12, land: 36}
    with table(pool, 1, life=45, opponent={away: 60} if away else None) as t:
        if away:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            play_other(t, away)
            main(t, 3)
            cast(t, name, land, 3)
        else:
            cost = _mana(next(c for c in t.own["hand"] if c["name"] == helper))
            for j in range(len(cost)):
                main(t, 1 + 2*j)
                t.use("hand", land)
            pay(t, cost)
            _resolve(t, helper, t.use("hand", helper))
            cast(t, name, land, 1 + 2*len(cost))


def cast(t, name, land, start=1):
    face = next(c for c in t.own["hand"] if c["name"] == name)
    assert face["printingKey"] == KEYS[name]
    costs = _mana(dict(face, manaCost=face["manaCost"].replace("{X}", "{2}")))
    for j in range(len(costs)):
        main(t, start + 2*j)
        t.use("hand", land)
    pay(t, costs)
    card = t.use("hand", name)
    assert card["printingKey"] == face["printingKey"]
    if "{X}" in card["manaCost"]:
        t.choose(next(k for k, v in t.options.items() if v == "2"))
    from wave_protocol import _advance
    seen = False
    for _ in range(52):
        if any(s["source"]["name"] == name for s in t.view["stackItems"]):
            for view in t.frame["views"]:
                assert any(s["source"]["printingKey"] == face["printingKey"] for s in view["stackItems"])
            seen = True
        if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            assert seen
            for view in t.frame["views"]:
                owner = view["players"][name == "Akroan Horse"]
                if name == "Ghastly Remains":
                    assert name in owner["graveyard"]
                else:
                    body = next(c for c in owner["battlefield"] if c["name"] == name)
                    assert body["printingKey"] == face["printingKey"] and body["id"] != card["id"]
            return
        if name == "Unstoppable Ash" and "confirm-cards" in t.options and not any(x.get("selected") for x in t.request["options"]):
            t.choose(next(k for k in t.options if k.startswith("card:")))
        elif name == "Brinelin, the Moon Kraken" and "no" in t.options:
            t.choose("no")
        elif name == "Unstoppable Ash" and "yes" in t.options:
            t.choose("yes")
        else:
            _advance(t)
    raise AssertionError((name, t.options))

