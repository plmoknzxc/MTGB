"""Require both seats to observe the same printing and the resolved permanent."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = i in (7101,7108,7110,7116,7121,7122,7128,7133,7141,7143,7148,7160,7163,7165,7166,7168,7170,7306,7307,7308,7312,7313,7316,7322,7335,7340,7348,7349,7366,7370,7374)
    helper = helper or i==7338
    other = {7338:"Street Wraith",7101:"Ornithopter",7116:"Raging Goblin",7374:"Raging Goblin"}.get(i,"Memnite")
    pool = {name:12,land:48} if not helper else {name:12,other:12,land:36}
    with table(pool,1,life=45) as t:
        start = 1
        if i==7338:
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
        costs = _mana(face) + (["G","G"] if i==7152 else [])
        for j in range(len(costs)):
            main(t, start+2*j)
            t.use("hand",land)
        pay(t,costs)
        card = t.use("hand",name)
        assert card["printingKey"] == KEYS[name]
        _resolve(t,name,card)
