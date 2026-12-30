"""Require both seats to observe the same printing and the resolved permanent."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = i in (6629,6637,6651,6655,6665,6669,6679,6686,6792,6793,6794,6802,6810,6815,6816,6818,6820,6823,6831,6841,6842,6848)
    helper = helper or i in (6835,6852)
    other = {6793:"Raging Goblin",6818:"Raging Goblin",6820:"Ornithopter",6835:"Street Wraith"}.get(i,"Memnite")
    if i==6648:land="Forest"
    pool = {name:12,land:48} if not helper else {name:12,other:12,land:36}
    with table(pool,1,life=45) as t:
        start = 1
        if i==6835:
            t.use("hand",other)
            for _ in range(20):
                if other in t.own["graveyard"] and not t.view["stackCount"]:
                    break
                _advance(t)
            assert other in t.own["graveyard"]
        elif helper:
            if other=="Raging Goblin":
                t.use("hand",land)
                pay(t,["R"])
                start=3
            _resolve(t,other,t.use("hand",other))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(face)
        for j in range(len(costs)):
            main(t, start+2*j)
            t.use("hand",land)
        if i==6648:
            for _ in costs:t.use("battlefield",land)
        else:
            pay(t,costs)
        card = t.use("hand",name)
        assert card["printingKey"] == KEYS[name]
        if i==6852:
            for view in t.frame["views"]:
                assert any(item["source"]["printingKey"] == KEYS[name] for item in view["stackItems"])
            for _ in range(12):
                if not t.view["stackCount"]:
                    break
                _advance(t)
            assert t.request["kind"]=="InputSelectCardsFromList"
            t.choose(next(k for k in t.options if k.startswith("card:")))
            if "confirm-cards" in t.options:
                t.choose("confirm-cards")
            assert other in t.own["graveyard"]
            for view in t.frame["views"]:
                assert any(c["printingKey"]==KEYS[name] for c in view["players"][0]["battlefield"])
            return
        _resolve(t,name,card)
