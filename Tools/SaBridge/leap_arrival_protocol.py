"""Batch 191, two-seat arrival source identity and final-zone checks."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    assert spec['lane'] == 'arrival'
    land = "Mana Confluence"
    helper = name in {"Fear of Abduction", "Demonlord of Ashmouth", "Rancor",
                      "Griffin Guide", "Elephant Guide", "Aethersnipe", "Lokhust Heavy Destroyer"}
    pool = {name: 12, land: 48}
    if helper:
        pool = {name: 12, "Memnite": 12, land: 36}
    with table(pool, 1, life=45) as t:
        if helper:
            _resolve(t, "Memnite", t.use("hand","Memnite"))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(face)
        if name == "Benevolent River Spirit":
            costs += ["U"] * 5
        for i in range(len(costs)):
            main(t, 1+2*i)
            t.use("hand", land)
        pay(t, costs)
        card = t.use("hand", name)
        assert card["printingKey"] == KEYS[name]
        if name not in {"Enemy of Enlightenment","Drake Familiar","Aethersnipe","Demonlord of Ashmouth","Lokhust Heavy Destroyer"}:
            return _resolve(t, name, card)
        seen = False
        for _ in range(45):
            if any(s["source"]["name"] == name for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["source"]["printingKey"] == KEYS[name] for s in view["stackItems"])
                seen = True
            elif not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert seen
                if name in {"Enemy of Enlightenment","Drake Familiar"}:
                    assert name in t.own["graveyard"]
                elif name == "Aethersnipe":
                    assert any(c["printingKey"] == KEYS[name] and c["id"] != card["id"]
                              for c in t.own["battlefield"] + t.own["hand"])
                else:
                    assert (name in t.own["graveyard"] or any(c["printingKey"] == KEYS[name] for c in t.own["exileCards"]) or
                            any(c["printingKey"] == KEYS[name] for c in t.own["battlefield"]))
                return
            _advance(t)
        raise AssertionError((name,t.request["kind"],t.options))
