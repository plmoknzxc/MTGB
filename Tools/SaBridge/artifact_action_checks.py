"""Use the original cost, search, targeting and reveal requests for token actions."""
from frontier_checks import key, until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from token_event_checks import destroy
from token_events import ACTION_TOKENS, CASES


def check(name, spec, colors):
    kind = spec["target"].removeprefix("action_")
    lander = kind.startswith("lander")
    blood = kind in ("blood", "odric")
    leaves = kind in ("mutagen_leaves", "lander_dies")
    helper = "Island" if lander else "Wind Drake" if kind == "odric" else "Memnite"
    with table({name:11, helper:24, "Mana Confluence":25}, 1, life=100,
               opponent={"Swamp":30, "Murder":30}) as t:
        for i in range(len(colors)):
            turn = 1+2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
        if not lander:
            if kind == "odric":
                pay(t, "UGG")
            t.use("hand", helper)
            turn += 2
            main(t, turn)
        pay(t, colors)
        t.use("hand", name)
        if leaves:
            main(t, turn)
            destroy(t, name)
        elif kind in ("mutagen_creature", "mutagen_other"):
            main(t, turn)
            t.use("hand", helper)
        until(t, lambda: any(x["description"] == spec["trigger"] for x in t.view["stackItems"]))
        for view in t.frame["views"]:
            assert view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
            assert not any(c.get("token") for c in view["players"][0]["battlefield"])
        main(t, t.view["turn"] + (1 if leaves else 2))
        token, = [c for c in t.own["battlefield"] if c.get("token")]
        assert token["tokenSourcePrintingKey"] == KEYS[name] and not token["tapped"]
        assert not token["creature"] and token["currentRules"] == ACTION_TOKENS[CASES[name]["key"]]
        pay(t, "GG" if lander else "G")
        before = t.own
        src = key(token)
        t.choose(src)
        if not lander:
            assert t.request["kind"] == ("InputSelectCardsFromList" if blood else "InputSelectTargets"), t.request
            t.choose("card:999999", reject=True)
            if blood:
                assert "弃" in t.request["message"]
                assert set(t.options) == {key(c) for c in before["hand"]} | {"cancel"}
                choice = before["hand"][-1]
                t.choose(key(choice))
            else:
                choice = permanent(before, helper)
                assert key(choice) in t.options and src not in t.options
            t.choose("cancel")
            assert before == t.own and not t.view["stackCount"]
            t.choose(src)
            t.choose(key(choice))
            if blood:
                t.choose("ok")
                assert t.own["handCount"] == before["handCount"]-1
                assert t.own["graveyardCards"][-1]["name"] == choice["name"]
        assert not any(c.get("token") for c in t.own["battlefield"])
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["tokenSourcePrintingKey"] == KEYS[name]
            assert item["description"] == token["currentRules"].split("：")[1].split("只能")[0]
        until(t, lambda: not t.view["stackCount"])
        if lander:
            assert t.request["kind"] == "InputSelectCardsFromList" and "基本地" in t.request["message"], t.request
            assert "ok" in t.options and len(t.options) > 1
            assert all(v == "海岛" for k, v in t.options.items() if k != "ok")
            t.choose("card:999999", reject=True)
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.choose("ok")
            assert t.own["libraryCount"] == before["libraryCount"]-1
            assert permanent(t.own, "Island")["tapped"]
        elif blood:
            assert t.own["handCount"] == before["handCount"]
            assert t.own["libraryCount"] == before["libraryCount"]-1
        elif kind == "map":
            assert t.request["kind"] == "RevealCards" and t.seat == 2
            top = t.request["previewCards"][0]["name"]
            t.choose("confirm-cards")
            if top == "Mana Confluence":
                assert t.own["handCount"] == before["handCount"]+1
            else:
                assert t.request["kind"] == "Surveil"
                t.choose(next(o for o in t.options if o.startswith("scry-bottom:")))
                assert t.own["graveyardCards"][-1]["name"] == top
                assert permanent(t.own, helper)["power"] == choice["power"]+1
            assert t.own["libraryCount"] == before["libraryCount"]-1
        else:
            after = next(c for c in t.own["battlefield"] if key(c) == key(choice))
            assert (after["power"],after["toughness"]) == (choice["power"]+1,choice["toughness"]+1)
