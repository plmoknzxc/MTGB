"""Dual-seat proof of the visible source and its post-resolution zone."""
import stride_profiles
from land_smoke import KEYS, table
from wave_protocol import _resolve, _mana
from static_smoke import main


def check(name, spec):
    from pipeline_smoke import pay

    seq = stride_profiles.cases()[name]["case"]
    land = "Mana Confluence"
    pool = {name: 12, land: 48}
    if seq in (24,87):
        pool = {name:12, "Ornithopter":12, land:36}
    if seq == 87:
        pool = {name:12, "Endless One":12, land:36}
    with table(pool, 1, life=40) as t:
        if seq == 87:
            t.use("hand", "Endless One")
            t.choose(next(k for k, v in t.options.items() if v == "0"))
            main(t, 1)
            assert "Endless One" in t.own["graveyard"]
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
        _resolve(t, name, played)
