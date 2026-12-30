"""Exercise real targeted casts, cancellation, attachment links and state-based deaths."""
from creature_aura import CASES, STRIP
from equipment_smoke import key
from land_smoke import table
from static_smoke import main, permanent


def check(name, spec, colors):
    from pipeline_smoke import pay
    with table({name: 12, "Ornithopter": 4, "Mana Confluence": 44}, 1, life=40) as t:
        for i in range(len(colors)):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
        t.use("hand", "Ornithopter")
        main(t, turn)
        host = permanent(t.own, "Ornithopter")
        pay(t, colors)
        life = t.own["life"]
        card = t.use("hand", name)
        assert t.request["kind"] == "InputSelectTargets"
        assert t.request["message"] == spec["trigger"]
        assert set(t.options) == {key(host), "cancel"}
        t.choose(key(card), reject=True)
        t.choose("cancel")
        assert not t.view["stackItems"]
        t.use("hand", name)
        t.choose(key(host))
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["name"] == name and item["description"] == spec["trigger"]
            target, = item["targets"]
            assert target["kind"] == "card" and target["id"] == host["id"]
        if spec.get("life"):
            t.forward(lambda: t.view["stackCount"] == 1 and t.view["stackItems"][0]["description"] == spec["entry"])
            assert t.own["life"] == life
        main(t, turn)
        assert t.own["life"] == life + spec.get("life", 0)
        x, y = spec["power"], spec["toughness"] + (0 if spec["base"] else 2)
        for view in t.frame["views"]:
            seat = view["players"][0]
            if y <= 0:
                assert sorted(seat["graveyard"]) == sorted([name, "Ornithopter"])
                continue
            aura = permanent(seat, name)
            obj, = [c for c in seat["battlefield"] if c["id"] == host["id"]]
            assert aura["attachedToId"] == host["id"] and obj["attachedByIds"] == [aura["id"]]
            assert (obj["power"], obj["toughness"]) == (x, y)
            mode = CASES[name]["mode"]
            if mode in STRIP:
                assert obj["currentRules"] == "" and obj["originalRules"].startswith("Flying")
                assert "FLYING" not in obj["keywords"]
            if mode in {"Frog", "Fish", "Bird", "Citizen", "Coward", "Knight", "Giant", "Zombie", "freeze"}:
                assert "Thopter" in obj["originalType"]
                assert ("Wall" if mode == "freeze" else mode) in obj["currentType"].split()
            if mode in {"Frog", "Fish", "Citizen", "Coward"}:
                assert "Thopter" not in obj["currentType"]
            if mode == "Citizen":
                assert obj["originalName"] == "Ornithopter" and obj["name"] == "合法商人"
            color = {"Frog":2, "Fish":2, "Citizen":17, "freeze":2, "Zombie":4, "black":4}.get(mode)
            if color:
                assert obj["hasColorBaseline"] and obj["originalColors"] == 0 and obj["currentColors"] == color
