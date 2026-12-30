"""Verify the two views of each trigger permanent's actual stack and battlefield object."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    land = "Mana Confluence"
    hosts = {'Destructive Urge','Favor of the Woods','Fungal Fortitude','Illusionary Armor','Insolence',"Latulla's Orders",'Mark of Eviction','Mark of the Oni'}
    equipment = {"Leering Emblem": (1, 1)}
    vehicles = {"Fell Flagship":(3,3),"Fire Nation Warship":(4,4),"Golden Argosy":(3,6),
                "Goliath Truck":(4,4),"Mobile Homestead":(3,3)}
    deck={name:12,land:48}
    if name in hosts or name in equipment: deck={name:12,land:36,"Memnite":12}
    with table(deck,1,life=40) as t:
        card=next(c for c in t.own["hand"] if c["name"]==name)
        assert card["printingKey"]==KEYS[name]
        if name in hosts or name in equipment: _resolve(t,"Memnite",t.use("hand","Memnite"))
        colors=_mana(card)
        for i in range(len(colors)):
            main(t,1+i*2)
            t.use("hand",land)
        pay(t,colors)
        played = t.use("hand", name)
        assert played["printingKey"] == card["printingKey"]
        _resolve(t, name, played)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == card["printingKey"] and body["id"] != played["id"]

        if name in equipment:
            main(t, len(colors) * 2 + 1)
            host = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
            pay(t, ["G","G"])
            t.use("battlefield", name)
            assert "佩带" in t.options["choice:0"]
            t.choose("choice:0")
            t.choose(f"card:{host['id']}")
            main(t, len(colors) * 2 + 1)
            for view in t.frame["views"]:
                equipped = next(c for c in view["players"][0]["battlefield"] if c["id"] == host["id"])
                assert (equipped["power"], equipped["toughness"]) == equipment[name]
    if name in vehicles:
        _crew(name, land, vehicles[name])


def _crew(name, land, stats):
    pilot = "Gigantosaurus"
    with table({name: 12, pilot: 12, land: 36}, 1, life=40) as t:
        for i in range(5):
            main(t, 1 + i * 2)
            t.use("hand", land)
        pay(t, ["G"] * 5)
        _resolve(t, pilot, t.use("hand", pilot))
        main(t, 3 + i * 2)
        card = next(c for c in t.own["hand"] if c["name"] == name)
        pay(t, _mana(card))
        _resolve(t, name, t.use("hand", name))
        host = next(c for c in t.own["battlefield"] if c["name"] == pilot)
        vehicle = t.use("battlefield", name)
        assert "搭载" in t.request["message"] and "ok" not in t.options
        t.choose(f"card:{host['id']}")
        t.choose("ok")
        main(t, 3 + i * 2)
        assert next(c for c in t.own["battlefield"] if c["id"] == host["id"])["tapped"]
        result = next(c for c in t.own["battlefield"] if c["id"] == vehicle["id"])
        assert (result["power"], result["toughness"]) == stats
