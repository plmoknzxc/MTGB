"""Exercise optional tap payments and preserve the chosen stack target in both seats."""
from counter_smoke import cast_from_hand, main
from equipment_smoke import key
from land_smoke import table
from pump_smoke import resolve


def payment(first, counter):
    spell = "Metallic Rebuke" if counter else "Halo Hopper"
    land = "Island" if counter else "Forest"
    with table({land: 20, "Ornithopter": 26, spell: 14}, first, opponent={"Ornithopter": 60}) as t:
        t.use("hand", land)
        for _ in range(2):
            t.use("hand", "Ornithopter")
            resolve(t)
        if counter:
            main(t, 2)
            cast_from_hand(t, "Ornithopter")
            t.forward(lambda: t.seat == first)
            target, = t.view["stackItems"]
        before = t.own["battlefield"]
        a, b = [key(c) for c in before if not c["land"]]
        for cancel in (True, False):
            t.use("hand", spell)
            if counter:
                t.choose("stack:" + str(target["id"]))
            assert t.request["kind"] == "InputSelectCardsFromList"
            assert (t.request["minCount"], t.request["maxCount"]) == (0, 2)
            assert ("拼造" if counter else "召集") in t.request["message"]
            assert "自动支付" in t.request["message"]
            assert set(t.options) == {a, b, "ok", "cancel"}
            t.choose(key(next(c for c in before if c["land"])), reject=True)
            if cancel or first == 1:
                for obj, expected in [(a, {a}), (b, {a, b}), (a, {b})]:
                    t.choose(obj)
                    assert {c["id"] for c in t.request["options"] if c.get("selected")} == expected
                    assert t.own["battlefield"] == before
            old = t.request["requestId"]
            t.choose("cancel" if cancel else "ok")
            t.choose("ok", reject=True, stale=old)
            if cancel:
                assert t.own["battlefield"] == before and t.request["kind"] == "InputPassPriority"
        item = t.view["stackItems"][0]
        assert item["source"]["name"] == spell and all(c["tapped"] for c in t.own["battlefield"])
        if counter:
            assert item["targets"][0]["stackId"] == target["id"]
        resolve(t)
        if counter:
            assert spell in t.own["graveyard"] and "Ornithopter" in t.opp["graveyard"]
        else:
            assert any(c["name"] == spell and not c["tapped"] for c in t.own["battlefield"])


def tap_token(first, name, cost, token, keyword, accept=True):
    land = "Savannah" if cost == 2 else "Tundra"
    hopper = "Halo Hopper"
    deck = {land:30, name:15, hopper:15} if first == 1 else {name:15, land:30, hopper:15}
    with table(deck, first) as t:
        for i in range(cost):
            main(t, 2*i+1)
            t.use("hand", land)
        t.use("hand", name)
        resolve(t)
        main(t, 2*cost+1)
        before = t.own["battlefield"]
        source, = [card for card in before if card["name"] == name]
        for cancel in (True, False):
            t.use("hand", hopper)
            t.choose(key(source))
            assert t.own["battlefield"] == before and t.view["stackCount"] == 0
            t.choose("cancel" if cancel else "ok")
            if cancel:
                assert t.own["battlefield"] == before and t.view["stackCount"] == 0
        optional = name == "Stonybrook Schoolmaster"
        for view in t.frame["views"]:
            trigger, spell = view["stackItems"]
            assert trigger["source"]["name"] == name and spell["source"]["name"] == hopper
            assert trigger["kind"] == "trigger" and "派出1个1/1" in trigger["description"]
            assert trigger["description"].startswith("你可以") == optional
        t.choose("ok")
        t.choose("ok")
        if optional:
            assert t.request["kind"] == "InputConfirm" and t.seat == first
            assert "是否派出" in t.request["message"] and "人鱼" in t.request["message"]
            t.choose("yes" if accept else "no")
        assert t.view["stackCount"] == 1
        for view in t.frame["views"]:
            field = view["players"][first-1]["battlefield"]
            assert next(c for c in field if c["id"] == source["id"])["tapped"]
            made = [c for c in field if c.get("token")]
            assert len(made) == int(accept)
            if made:
                c, = made
                assert c["tokenSourcePrintingKey"] == source["printingKey"] and c["name"] == token
                assert not c["tapped"] and not c["attacking"] and c["keywords"] == keyword
        resolve(t)
        assert any(c["name"] == hopper for c in t.own["battlefield"])


if __name__ == "__main__":
    for seat in (1, 2):
        payment(seat, False)
        payment(seat, True)
        tap_token(seat, "Emmara, Soul of the Accord", 2, "Soldier Token", ["LIFELINK"])
        tap_token(seat, "Pestered Wellguard", 4, "Faerie Token", ["FLYING"])
        for accept in (True, False):
            tap_token(seat, "Stonybrook Schoolmaster", 3, "Merfolk Wizard Token", [], accept)
        print("PASS convoke, improvise, cancel, automatic payment and stack target", seat)
