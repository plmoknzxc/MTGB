"""Growth triggers use the original ability order, stack and P1P1 counter fields."""
from delve_smoke import submit
from land_smoke import table
from pump_smoke import main, resolve

CAT = "Ajani's Pridemate"
TEXT = "在此生物上放置1个+1/+1指示物。"


def twins(first):
    with table({"Plains": 28, CAT: 19, "Sacred Nectar": 13}, first) as t:
        for turn in (1, 3, 5):
            main(t, turn)
            if turn < 5:
                t.use("hand", "Plains")
            if turn > 1:
                t.use("hand", CAT)
                resolve(t)
        main(t, 7)
        t.use("hand", "Sacred Nectar")
        t.choose("ok")
        t.choose("ok")
        assert t.own["life"] == 24
        assert t.request["kind"] == "OrderAbilities" and t.seat == first
        abilities = [o["ability"] for o in t.request["options"] if "ability" in o]
        assert len(abilities) == 2 and all(a["description"] == TEXT for a in abilities)
        order = [a["source"]["id"] for a in reversed(abilities)]
        assert len(set(order)) == 2
        submit(t, [1, 1], reject=True)
        submit(t, [a["id"] for a in reversed(abilities)])
        for done in range(3):
            for view in t.frame["views"]:
                items = view["stackItems"]
                assert [s["source"]["id"] for s in items] == order[done:]
                assert all(s["kind"] == "trigger" and not s.get("targets") and s["description"] == TEXT
                           for s in items)
                cats = {c["id"]: c for c in view["players"][first-1]["battlefield"] if c["name"] == CAT}
                assert set(cats) == set(order)
                for i, key in enumerate(order):
                    c = cats[key]
                    power = 2 + int(i < done)
                    assert (c["power"], c["toughness"]) == (power, power)
                    if i < done:
                        assert c["counters"] == [{"kind": "P1P1", "label": "+1/+1", "count": 1}]
                        assert c["hasStatBaseline"] and (c["basePower"], c["baseToughness"]) == (2, 2)
                    else:
                        assert not c.get("counters")
            if done < 2:
                t.choose("ok")
                t.choose("ok")


def multiple_draws(first):
    deck = {"Oneirophage": 18, "Divination": 15, "Island": 27} if first == 1 else {
        "Island": 27, "Oneirophage": 18, "Divination": 15}
    with table(deck, first) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", "Island")
        t.use("hand", "Oneirophage")
        resolve(t)
        main(t, 9)
        t.use("hand", "Divination")
        t.choose("ok")
        t.choose("ok")
        # This source already triggered at draw step. Two more identical
        # triggers need separate priority windows, but no ordering prompt.
        for count in (1, 2, 3):
            assert t.request["kind"] == "InputPassPriority"
            for view in t.frame["views"]:
                card, = [c for c in view["players"][first-1]["battlefield"] if c["name"] == "Oneirophage"]
                assert card["counters"][0]["count"] == count
                assert len(view["stackItems"]) == 3 - count
                assert all(s["description"] == TEXT and s["source"]["id"] == card["id"]
                           for s in view["stackItems"])
            if count < 3:
                t.choose("ok")
                t.choose("ok")


if __name__ == "__main__":
    for seat in (1, 2):
        twins(seat)
        multiple_draws(seat)
        print("PASS separate sources, ordering and repeated growth triggers", seat)
