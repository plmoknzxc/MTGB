"""Require both seats to observe the same printing and the resolved permanent."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    i = spec["fixture"]
    land = "Mana Confluence"
    helper = i in {5142,5143,5147,5162,5170,5172,5173,5177,5184,5186,5195,5313,5332,5333,5342,5347,5363,5368,5369}
    if i in (5326,5360):
        land = "Snow-Covered Swamp" if i == 5326 else "Swamp"
    pool = {name:12,land:48}
    if helper or i in (5346,5362):
        pool = {name:12,"Memnite":12,land:36}
    if i==5346:
        pool={name:12,"Blood Pet":12,land:36}
    with table(pool,1,life=45) as t:
        if helper or i==5362:
            _resolve(t,"Memnite",t.use("hand","Memnite"))
        face = next(c for c in t.own["hand"] if c["name"] == name)
        assert face["printingKey"] == KEYS[name]
        costs = _mana(face)
        for j in range(len(costs)):
            main(t, 1+2*j)
            t.use("hand",land)
            if j==0 and i==5346:
                pay(t,["B"])
                _resolve(t,"Blood Pet",t.use("hand","Blood Pet"))
        if i==5346:
            # Sacrifice a creature before paying the additional graveyard cost.
            t.use("battlefield","Blood Pet")
            if "choice:0" in t.options:
                t.choose("choice:0")
            t.forward(lambda: any(c["name"]=="Blood Pet" for c in t.own["graveyardCards"]))
        if i not in (5326,5360):
            pay(t,costs)
        card = t.use("hand",name)
        assert card["printingKey"] == KEYS[name]
        _resolve(t,name,card)
