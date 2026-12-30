"""Two-seat visibility, stack identity and permanent resolution for leap triggers."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _mana, _resolve


def check(name, spec):
    land = "Mana Confluence"
    copies = 23 if name in {'Ambergris, Citadel Agent', 'Ninja of the Deep Hours', 'Roadkill Rodney'} else 12
    with table({name: copies, land: 60 - copies}, 1, life=40) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        colors = _mana(card)
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", land)
        pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == card["printingKey"]
        _resolve(t, name, played)
        assert any(c["printingKey"] == card["printingKey"] for c in t.own["battlefield"])
        _secondary(t, name)

def _secondary(t, name):
    if name == "Ambergris, Citadel Agent":
        main(t, 7)
        src = t.use("battlefield", name)
        assert "精进" in t.request["message"]
        discard = next(c for c in t.own["hand"] if c["name"] == name)
        t.choose("card:" + str(discard["id"]))
        t.choose("ok")
        main(t, 7)
        for view in t.frame["views"]:
            face = next(c for c in view["players"][0]["battlefield"] if c["id"] == src["id"])
            assert face["stateName"] == "SpecializeR"
            assert face["name"] == "Ambergris, Agent of Destruction"
            assert face["printingKey"] == src["printingKey"]
            assert "伤害" in face["currentRules"]
    elif name == "Roadkill Rodney":
        for turn in (5, 7, 9):
            main(t, turn)
            t.use("hand", "Mana Confluence")
        pay(t, ["G"] * 5)
        t.use("hand", name)
        assert "小队" in t.request["message"] and "{3}" in t.request["message"]
        assert "choice:1" in t.options and "choice:2" not in t.options
        t.choose("choice:1")
        main(t, 9)
        squad = [c for c in t.own["battlefield"] if c["name"] == name]
        assert len(squad) == 3
        assert sum(bool(c.get("token")) for c in squad) == 1
        assert all(c["printingKey"] == KEYS[name] for c in squad)
    elif name == "Ninja of the Deep Hours":
        main(t, 9)
        old = next(c for c in t.own["battlefield"] if c["name"] == name)
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose(f"attack:{old['id']}:player:2")
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority"
                  and any("card:"+str(c["id"]) in t.options for c in t.own["hand"] if c["name"] == name))
        pay(t, ["G", "U"])
        t.use("hand", name)
        assert "忍术" in t.options["choice:0"]
        t.choose("choice:0")
        assert "未受阻挡" in t.request["message"]
        t.choose("card:"+str(old["id"]))
        t.choose("ok")
        t.forward(lambda: not t.view["stackCount"])
        new = next(c for c in t.own["battlefield"] if c["name"] == name)
        assert old["id"] != new["id"] and new["attacking"] and new["tapped"]
        assert new["printingKey"] == old["printingKey"]

