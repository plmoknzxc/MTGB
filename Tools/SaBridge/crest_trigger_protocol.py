"""Verify the two views of each trigger permanent's actual stack and battlefield object."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    land = "Mana Confluence"
    hosts = {"Binding Grasp", "Ice Cage", "Narcolepsy", "Shielded by Faith", "Unstable Mutation",
             "Goldvein Pick", "Silent-Blade Oni", "Spring-Leaf Avenger"}
    deck = {name: 12, land: 48}
    if name in hosts:
        deck = {name: 12, "Memnite": 12, land: 36}
    if name == "Territorial Kavu":
        deck = {name: 12, "Forest": 12, land: 36}
    with table(deck, 1, life=40) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in hosts:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        colors = _mana(card)
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", "Forest" if name == "Territorial Kavu" and i == 0 else land)
        pay(t, ["R"] if name == "Territorial Kavu" else colors)
        played = t.use("hand", name)
        assert played["printingKey"] == card["printingKey"]
        _resolve(t, name, played)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["name"] == name)
            assert body["printingKey"] == card["printingKey"] and body["id"] != played["id"]

        if name == "Goldvein Pick":
            main(t, 5)
            host = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
            pay(t, ["G"])
            t.use("battlefield", name)
            assert "佩带" in t.options["choice:0"]
            t.choose("choice:0")
            t.choose(f"card:{host['id']}")
            main(t, 5)
            body = next(c for c in t.own["battlefield"] if c["id"] == host["id"])
            assert (body["power"], body["toughness"]) == (2, 2)
    if name in {"Silent-Blade Oni", "Spring-Leaf Avenger"}:
        _ninja(name, deck, land)
    if name in {"Salvation Engine", "Weatherlight", "Hoard Hauler"}:
        _crew(name, land)


def _ninja(name, deck, land):
    colors = ["G"] * 4 + ["U", "B"] if name == "Silent-Blade Oni" else ["G"] * 4
    with table(deck, 1, life=40) as t:
        _resolve(t, "Memnite", t.use("hand", "Memnite"))
        old = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", land)
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose(f"attack:{old['id']}:player:2")
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority"
                  and any(f"card:{c['id']}" in t.options for c in t.own["hand"] if c["name"] == name))
        pay(t, colors)
        t.use("hand", name)
        assert "忍术" in t.options["choice:0"]
        t.choose("choice:0")
        assert "未受阻挡" in t.request["message"]
        t.choose(f"card:{old['id']}")
        t.choose("ok")
        t.forward(lambda: not t.view["stackCount"])
        new = next(c for c in t.own["battlefield"] if c["name"] == name)
        assert new["attacking"] and new["tapped"] and new["printingKey"] == KEYS[name]
        assert any(c["name"] == "Memnite" and c["id"] != old["id"] for c in t.own["hand"])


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
            "Salvation Engine": (6, 10), "Weatherlight": (4, 5), "Hoard Hauler": (5, 5)
        }[name]
