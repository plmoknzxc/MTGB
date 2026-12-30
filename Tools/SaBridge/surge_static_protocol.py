"""Dual-seat proof of the visible source and its post-resolution zone."""
from land_smoke import KEYS, table
from wave_protocol import _resolve, _mana
from static_smoke import main


def check(name, spec):
    from pipeline_smoke import pay

    seq = spec["fixture"] - 3400
    land = "Island" if seq == 90 else "Mana Confluence"
    pool = {name: 12, land: 48}
    if seq in (20, 48, 53, 56, 62, 64, 77, 86, 94):
        pool = {name: 12, "Ornithopter": 12, land: 36}
    with table(pool, 1, life=40) as t:
        if "Ornithopter" in pool:
            _resolve(t, "Ornithopter", t.use("hand", "Ornithopter"))
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        colors = _mana({**card, "manaCost": card["manaCost"].replace("{X}", "{2}")})
        for i in range(len(colors)):
            main(t, 1 + 2*i)
            t.use("hand", land)
        if land != "Island":
            pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == KEYS[name]
        if seq in (21, 49, 98):
            t.choose(next(k for k, v in t.options.items() if v == "2"))
        _resolve(t, name, played)

