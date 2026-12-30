"""Require both seats to observe the same printing and the resolved permanent."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = i in (6108,6110,6117,6302,6118,6122,6124,6130,6132,6135,6137,6149,6150,6160,
                   6299,6301,6304,6312,6313,6321,6330,6340,6341,6342,6371)
    pool = {name:12,land:48} if not helper else {name:12,"Memnite":12,land:36}
    with table(pool,1,life=45) as t:
        if helper:
            _resolve(t,"Memnite",t.use("hand","Memnite"))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(face)
        for j in range(len(costs)):
            main(t, 1+2*j)
            t.use("hand",land)
        pay(t,costs)
        card = t.use("hand",name)
        assert card["printingKey"] == KEYS[name]
        if i not in (6110,6127,6161):
            _resolve(t,name,card)
            return
        seen = False
        for _ in range(50):
            if t.view["stackCount"]:
                if any(c["source"]["name"]==name for c in t.view["stackItems"]):
                    assert all(any(c["source"]["printingKey"]==KEYS[name] for c in v["stackItems"]) for v in t.frame["views"])
                    seen=True
            elif t.request["kind"]=="InputPassPriority":
                assert seen
                if i==6110:
                    assert any(c["printingKey"]==KEYS[name] and c["id"]!=card["id"] for c in t.own["hand"])
                elif i==6161:
                    assert any(c["printingKey"]==KEYS[name] for c in t.frame["views"][1]["players"][1]["battlefield"])
                else:
                    assert name in t.own["graveyard"]
                return
            _advance(t)
        raise AssertionError(name)
