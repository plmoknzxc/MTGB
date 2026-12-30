"""Two-seat cast, printing identity and resolution of the arrival fixtures."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    i = spec["fixture"]
    land = {7845: "Mountain", 7859: "Plains", 7952: "Snow-Covered Plains",
            7911: "Forest", 7995: "Forest"}.get(i, "Mana Confluence")
    helper = i in (7834, 7844, 7846, 7856, 7896, 7903, 7930, 7963, 7969, 7975, 7985,
                   7991, 7993, 7998, 8008, 8009, 8024, 8028, 8039, 8047, 8056, 8059,
                   8069, 8080, 8087, 8088)
    pool = {name: 12, land: 48}
    if i == 7845:
        pool = {name: 12, "Mountain": 12, "Mana Confluence": 36}
    helper_name = "Ornithopter" if i == 8059 else "Memnite"
    if helper:
        pool = {name: 12, helper_name: 12, land: 36}
    if i == 7981:
        pool = {name: 12, "Changeling Outcast": 12, land: 36}
    with table(pool, 1, life=45) as t:
        if helper:
            _resolve(t, helper_name, t.use("hand", helper_name))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        variable = "{X}" in face["manaCost"]
        costs = _mana(dict(face, manaCost=face["manaCost"].replace("{X}", "{1}")))
        if i in (7835, 7852):
            costs[0] = "U" if i == 7835 else "W"
        if i == 7981:
            t.use("hand", land)
            pay(t, ["B"])
            _resolve(t, "Changeling Outcast", t.use("hand", "Changeling Outcast"))
        if i == 8018:
            costs += ["G"] * 3
        if i == 7845:
            t.use("hand", land)
            land = "Mana Confluence"
        for j in range(len(costs)):
            main(t, 1 + 2*j + 2*(i in (7845, 7981)))
            t.use("hand", land)
        if land == "Mana Confluence":
            pay(t, costs)
        card = t.use("hand", name)
        assert card["printingKey"] == KEYS[name]
        if variable:
            t.choose(next(k for k, v in t.options.items() if v == "1"))
        _resolve(t, name, card)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == face["printingKey"] and body["id"] != card["id"]
