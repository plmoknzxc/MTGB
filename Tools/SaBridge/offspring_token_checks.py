"""Generated creatures own their triggers, including after they leave play."""
from delve_smoke import submit
from frontier_checks import until
from land_smoke import KEYS, table
from static_smoke import main


def check(name, spec, colors):
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("offspring_")
    death = kind in ("pest", "pest_entry", "devil")
    helper = "Wrath of God" if death else "Tormod's Crypt"
    land = "Mana Confluence"
    with table({name: 12, helper: 4, land: 44}, 1, life=100, opponent={"Island": 60}) as t:
        def tokens():
            return [c for c in t.own["battlefield"] if c.get("token")]

        def ordered():
            until(t, lambda: t.request["kind"] == "OrderAbilities")
            opts = [o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
            submit(t, list(range(len(opts), 0, -1)))
            return opts

        for i in range(max(len(colors), 4)):
            turn = 1 + i*2
            main(t, turn)
            t.use("hand", land)
        pay(t, colors)
        t.use("hand", name)
        if kind == "bird":
            turn += 2
            main(t, turn)
            assert not tokens()
            t.use("hand", land)
        if kind in ("bird", "wizard", "pest_entry"):
            until(t, lambda: any(item["kind"] == "trigger" for item in t.view["stackItems"]))
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["description"] == spec["trigger"]
            assert item["source"]["printingKey"] == KEYS[name]
        main(t, turn)
        ids = {c["id"] for c in tokens()}
        assert len(ids) == spec["ops"][0][1]
        for c in tokens():
            assert not c["printingKey"] and c["tokenSourcePrintingKey"] == KEYS[name]
            assert c["ownerSeat"] == 1 and ("死去" if death else "每当") in c["currentRules"]

        if death:
            turn += 2
            main(t, turn)
            pay(t, "WWGG")
            before = [p["life"] for p in t.view["players"]]
            t.use("hand", helper)
            if len(ids) > 1:
                opts = ordered()
                assert {o["source"]["id"] for o in opts} == ids
                assert all("死去" in o["description"] for o in opts)
            if kind == "devil":
                for i in range(len(ids)):
                    until(t, lambda: t.request["kind"] == "InputSelectTargets")
                    assert "目标" in t.request["message"] and "cancel" not in t.options
                    assert t.request["sourceCardId"] in ids and t.request["sourceCard"]["token"]
                    assert t.request["sourceCard"]["tokenSourcePrintingKey"] == KEYS[name]
                    t.choose("player:2")
            until(t, lambda: t.view["stackCount"] == len(ids) and not tokens())
            for view in t.frame["views"]:
                assert {it["source"]["id"] for it in view["stackItems"]} == ids
                assert all("死去" in it["description"] for it in view["stackItems"])
            main(t, turn)
            if kind == "devil":
                before[1] -= len(ids)
            else:
                before[0] += len(ids)
            assert [p["life"] for p in t.view["players"]] == before
        elif kind == "wizard":
            before = t.opp["life"]
            t.use("hand", helper)
            assert t.view["stackCount"] == 2
            item = next(it for it in t.view["stackItems"] if it["kind"] == "trigger")
            assert item["source"]["id"] in ids and "1点伤害" in item["description"]
            until(t, lambda: t.view["stackCount"] == 1)
            assert t.opp["life"] == before - 1
        elif kind == "bird":
            turn += 2
            main(t, turn)
            t.use("hand", land)
            opts = ordered()
            assert len(opts) == 2
            assert any(o["source"]["id"] in ids and "+1/+0" in o["description"] for o in opts)
            main(t, turn)
            assert len(tokens()) == 2 and all(c["power"] == (3 if c["id"] in ids else 2) for c in tokens())
            main(t, turn + 2)
            assert [c["power"] for c in tokens()] == [2, 2]

