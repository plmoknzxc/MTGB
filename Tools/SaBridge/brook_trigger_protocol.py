"""Verify the two views of each trigger permanent's actual stack and battlefield object."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    land = "Mana Confluence"
    hosts = {"Call of the Full Moon", "Call to the Kindred", "Yoke of the Damned"}
    equipment = {"Captain's Claws": (2, 1), "Mystery Key": (1, 1), "Shard of Broken Glass": (2, 1),
                 "Ring of Valkas": (1, 1)}
    vehicles = {"Mobile Garrison": (3, 4), "Mizzium Tank": (3, 2), "Parhelion II": (5, 5),
                "Subterranean Schooner": (3, 4)}
    deck = {name: 12, land: 48}
    if name in hosts or name in equipment:
        deck = {name: 12, "Memnite": 12, land: 36}
    if name == "Apocalypse Demon":
        deck = {name: 12, "Sacred Nectar": 12, land: 36}
    if name == "Boreal Outrider":
        land = "Snow-Covered Forest"
        deck = {name: 12, "Llanowar Elves": 12, land: 36}
    opponent = {"Memnite": 60} if name == "Ashling, the Extinguisher" else None
    with table(deck, 1, life=40, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in hosts or name in equipment:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        colors = _mana(card)
        for i in range(len(colors)):
            if opponent and i == 1:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                remote = t.frame["views"][1]["players"][1]
                t.choose(f"card:{remote['hand'][0]['id']}")
                t.forward(lambda: len(t.opp["battlefield"]) == 1)
            main(t, 1 + i * 2)
            t.use("hand", land)
            if name == "Apocalypse Demon" and i == 1:
                pay(t, ["G", "W"])
                _resolve(t, "Sacred Nectar", t.use("hand", "Sacred Nectar"))
        if name == "Boreal Outrider":
            for _ in colors:
                t.use("battlefield", land)
        else:
            pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == card["printingKey"]
        _resolve(t, name, played)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == card["printingKey"] and body["id"] != played["id"]

            if name == "Apocalypse Demon":
                assert body["power"] == body["toughness"] == 1
        if name == "Boreal Outrider":
            main(t, len(colors) * 2 + 1)
            t.use("battlefield", land)
            _resolve(t, "Llanowar Elves", t.use("hand", "Llanowar Elves"))
            for view in t.frame["views"]:
                elf = next(c for c in view["players"][0]["battlefield"] if c["name"] == "Llanowar Elves")
                assert (elf["power"], elf["toughness"]) == (2, 2)
        if opponent:
            main(t, len(colors) * 2 + 1)
            assert len(t.opp["battlefield"]) == 1
            before = t.opp["graveyard"].count("Memnite")
            _attack(t, body)
            for view in t.frame["views"]:
                assert view["players"][1]["graveyard"].count("Memnite") == before + 1
                assert not view["players"][1]["battlefield"]
        if name in equipment:
            main(t, len(colors) * 2 + 1)
            host = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
            pay(t, ["G"])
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
        for i in range(8 if name == 'Parhelion II' else 5):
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
        if name == "Subterranean Schooner":
            # Crew once more after the vehicle has lost summoning sickness.
            main(t, 5 + i * 2)
            t.use("battlefield", name)
            t.choose(f"card:{host['id']}")
            t.choose("ok")
            main(t, 5 + i * 2)
            before = t.own["handCount"]
            _attack(t, result)
            for view in t.frame["views"]:
                side = view["players"][0]
                explorer = next(c for c in side["battlefield"] if c["id"] == host["id"])
                assert side["handCount"] == before
                assert (explorer["power"], explorer["toughness"]) == (11, 11)


def _attack(t, source):
    t.forward(lambda: t.request["kind"] == "InputAttack")
    t.choose(f"attack:{source['id']}:player:2")
    t.choose("ok")
    if source["name"] == "Subterranean Schooner":
        t.forward(lambda: any(k.startswith("scry-top:") for k in t.options))
        top, = [k for k in t.options if k.startswith("scry-top:")]
        assert top.replace("top", "bottom") in t.options
        t.choose(top)
    t.forward(lambda: t.view["phase"] == "MAIN2")
