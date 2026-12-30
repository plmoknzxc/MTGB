"""Verify the two views of each trigger permanent's actual stack and battlefield object."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    land = "Mana Confluence"
    hosts = {"Changing Loyalty", "Despondency", "Followed Footsteps", "Oni Possession",
             "Sigil of Sleep", "Mantle of Tides"}
    deck = {name: 12, land: 48}
    if name in hosts:
        deck = {name: 12, "Memnite": 12, land: 36}
    if name == "Ondu Spiritdancer":
        deck = {name: 12, "Rancor": 12, land: 36}
    with table(deck, 1, life=40) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in hosts:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        colors = _mana(card)
        repeat = name in {"Changing Loyalty", "Gary Clone"}
        if repeat:
            colors += ["G"] * 2
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", land)
        pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == card["printingKey"]
        if repeat:
            assert "支付{2}" in t.request["message"]
            assert set(t.options) == {"choice:0", "choice:1", "cancel"}
            t.choose("choice:1")
            if name == "Changing Loyalty":
                assert "目标生物" in t.request["message"]
                host = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
                t.choose(f"card:{host['id']}")
        _resolve(t, name, played)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == card["printingKey"] and body["id"] != played["id"]
            if repeat:
                assert sum(c["name"] == name for c in view["players"][0]["battlefield"]) == 2

        if name in {"Troubling Tribbles", "Followed Footsteps", "Conclave Evangelist", "Ondu Spiritdancer"}:
            _copy(t, name, body, len(colors) * 2 + 1)

        if name == "Mantle of Tides":
            for turn in (3, 5):
                main(t, turn)
                t.use("hand", land)
            host = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
            pay(t, ["G"] * 3)
            t.use("battlefield", name)
            assert "佩带" in t.options["choice:0"]
            t.choose("choice:0")
            t.choose(f"card:{host['id']}")
            main(t, 5)
            body = next(c for c in t.own["battlefield"] if c["id"] == host["id"])
            assert (body["power"], body["toughness"]) == (2, 3)
    if name in {"Great Gilded Boat", "Imperial Recovery Unit"}:
        _crew(name, land)


def _copy(t, name, body, turn):
    main(t, turn)
    model = name
    if name == "Conclave Evangelist":
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose(f"attack:{body['id']}:player:2")
        t.choose("ok")
        t.forward(lambda: t.view["phase"] == "MAIN2")
    elif name == "Followed Footsteps":
        model = "Memnite"
    elif name == "Ondu Spiritdancer":
        model = "Rancor"
        pay(t, ["G"])
        _resolve(t, model, t.use("hand", model))
    for view in t.frame["views"]:
        bodies = [c for c in view["players"][0]["battlefield"] if c["name"] == model]
        assert len(bodies) == 2
        token, = [c for c in bodies if c.get("token")]
        assert token["copy"] and token["tokenSourcePrintingKey"] == KEYS[model]


def _crew(name, land):
    pilot = "Gigantosaurus"
    with table({name: 12, pilot: 12, land: 36}, 1, life=40) as t:
        for i in range(5):
            main(t, 1 + i * 2)
            t.use("hand", land)
        pay(t, ["G"] * 5)
        _resolve(t, pilot, t.use("hand", pilot))
        main(t, 11)
        card = next(c for c in t.own["hand"] if c["name"] == name)
        pay(t, _mana(card))
        _resolve(t, name, t.use("hand", name))
        host = next(c for c in t.own["battlefield"] if c["name"] == pilot)
        vehicle = t.use("battlefield", name)
        assert "搭载" in t.request["message"] and "ok" not in t.options
        t.choose(f"card:{host['id']}")
        t.choose("ok")
        main(t, 11)
        assert next(c for c in t.own["battlefield"] if c["id"] == host["id"])["tapped"]
        result = next(c for c in t.own["battlefield"] if c["id"] == vehicle["id"])
        assert (result["power"], result["toughness"]) == {
            "Great Gilded Boat": (4, 4), "Imperial Recovery Unit": (3, 4)
        }[name]
