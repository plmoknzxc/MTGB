"""Exercise timing, conditional targeting and restricted mana through both seat views."""
from evasion_smoke import play_other
from frontier_checks import key, until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from token_event_checks import destroy
from token_events import CASES


def check(name, spec, colors):
    kind = spec["target"].removeprefix("limit_")
    price = {"usher":"WG", "liberator":"RGG", "untap":"WG", "security":"WW", "keeper":"G"}.get(kind, "")
    stone = kind.startswith("stone_")
    attack = kind in {"usher", "liberator", "untap"}
    opponent = {"Swamp":30, "Murder":30} if kind == "stone_dies" else {"Memnite":60}
    with table({name:11, "Memnite":24, "Mana Confluence":25}, 1, life=100, opponent=opponent) as t:
        for i in range(max(len(colors), len(price))):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if i == 0 and kind == "stone_count":
                for _ in range(2):
                    t.use("hand", "Memnite")
                    main(t, turn)
            if i == 0 and kind in ("odds", "keeper"):
                for _ in range(2):
                    until(t, lambda: t.seat == 2 and t.view["turn"] == 2
                          and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
                    play_other(t, "Memnite")
        pay(t, colors)
        t.use("hand", name)
        for view in t.frame["views"]:
            assert view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        if stone:
            if kind == "stone_dies":
                main(t, turn)
                assert not any(c.get("token") for c in t.own["battlefield"])
                destroy(t, name)
            until(t, lambda: any(x["description"] == spec["trigger"] for x in t.view["stackItems"]))
        elif kind != "odds":
            main(t, turn)
            src = key(permanent(t.own, name))
            turn += 2
            main(t, turn)
            if attack:
                assert src not in t.options
                until(t, lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
                t.choose(f"attack:{permanent(t.own, name)['id']}:player:2")
                t.choose("ok")
                until(t, lambda: t.seat == 1 and t.view["phase"] == "MAIN2")
            pay(t, price)
            before = t.own
            t.choose(src)
            if kind == "keeper":
                assert set(t.options) == {"player:2", "cancel"}, t.options
                t.choose("player:1", reject=True)
                t.choose("cancel")
                assert t.own == before and not t.view["stackCount"]
                t.choose(src)
                t.choose("player:2")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
            if kind != "odds":
                assert item["description"] == spec["trigger"], item["description"]
            assert not any(c.get("token") for c in view["players"][0]["battlefield"])
        until(t, lambda: not t.view["stackCount"])
        _, amount, tapped = spec["ops"][0]
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == (2 if kind == "stone_count" else amount)
            for card in made:
                assert card["tokenSourcePrintingKey"] == KEYS[name] and not card["printingKey"]
                assert card["ownerSeat"] == 1 and card["tapped"] == bool(tapped)
                if stone:
                    assert not card["creature"] and "神器" in card["currentRules"], card
                else:
                    _, power, toughness, *_ = CASES[name]["key"].split("_")
                    assert (card["power"], card["toughness"]) == (int(power), int(toughness))
        if stone:
            token = key(made[0])
            assert token not in t.options
            main(t, t.view["turn"] + (1 if t.view["turn"] % 2 == 0 else 2))
            before = t.own["manaPool"][5]
            t.choose(token)
            assert t.own["manaPool"][5] == before+1
            assert next(c for c in t.own["battlefield"] if key(c) == token)["tapped"]
        elif kind != "odds":
            assert src not in t.options
            if kind == "untap":
                assert not permanent(t.own, name)["tapped"]
            if kind == "exert":
                main(t, turn+2)
                assert permanent(t.own, name)["tapped"]
                main(t, turn+4)
                assert not permanent(t.own, name)["tapped"] and src in t.options
