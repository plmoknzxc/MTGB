"""Select an actual token, pay its cost and follow the effect to the end step."""
from frontier_checks import key, until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from token_event_checks import destroy
from token_events import CASES, UNIT_RULES


def check(name, spec, colors):
    kind = spec["target"].removeprefix("unit_")
    discard = kind in {"elves", "harrier"}
    dragon = kind == "dragon"
    spell = kind == "posse"
    # Put a real card with the same name in play before generating the copy.
    body = {"elves": "Llanowar Elves", "harrier": "Goldmeadow Harrier",
            "dragon": "Holy Strength"}.get(kind, "Memnite")
    with table({name:11, body:24, "Mana Confluence":25}, 1, life=100,
               opponent={"Swamp":30, "Murder":30}) as t:
        for i in range(4 if spell else len(colors)):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if not i and not dragon:
                if discard:
                    pay(t, "W" if kind == "harrier" else "G")
                t.use("hand", body)
                main(t, turn)
        if discard:
            turn += 2
            main(t, turn)
        pay(t, "GGRW" if spell else colors)
        t.use("hand", name)
        if spell:
            t.choose("choice:2")
        elif kind == "death":
            main(t, turn)
            destroy(t, name)
            turn += 5
        elif discard or dragon:
            turn += 2
            main(t, turn)
            if dragon:
                pay(t, "W")
                t.use("hand", body)
                t.choose(key(permanent(t.own, name)))
            else:
                pay(t, "W" if kind == "harrier" else "G")
                src = key(permanent(t.own, name))
                before = t.own
                t.choose(src)
                assert t.request["kind"] == "InputSelectCardsFromList" and "弃" in t.request["message"]
                card = before["hand"][-1]
                t.choose(key(card))
                t.choose("cancel")
                assert t.own == before and not t.view["stackCount"]
                t.choose(src)
                t.choose(key(card))
                t.choose("ok")
                assert t.own["graveyardCards"][-1]["name"] == card["name"]
        until(t, lambda: any(x["description"] == spec["trigger"] for x in t.view["stackItems"]))
        until(t, lambda: not t.view["stackCount"])
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == (2 if spell else 1)
            for c in made:
                assert c["tokenSourcePrintingKey"] == KEYS[name] and not c["printingKey"]
                if discard:
                    original, = [x for x in view["players"][0]["battlefield"]
                                 if x["name"] == body and not x.get("token")]
                    assert original["printingKey"] == KEYS[body] and original["id"] != c["id"]
                    assert c["name"] == body
                assert c["currentRules"] == UNIT_RULES[CASES[name]["key"]]
        src = key(made[0])
        if not dragon:
            assert src not in t.options
            turn += 1 if turn % 2 == 0 else 2
        main(t, turn)
        if kind == "elves":
            before = t.own["manaPool"][4]
            t.choose(src)
            assert t.own["manaPool"][4] == before+1 and not t.view["stackCount"]
            assert not permanent(t.own, body)["tapped"]
            return
        if dragon:
            for expected in [3,4]:
                pay(t, "R")
                t.choose(src)
                main(t, turn)
                assert next(c for c in t.own["battlefield"] if key(c)==src)["power"] == expected
            main(t, turn+2)
            assert next(c for c in t.own["battlefield"] if key(c)==src)["power"] == 2
            return
        if kind == "harrier":
            pay(t, "W")
        ally = permanent(t.own, body)
        before = t.own
        t.choose(src)
        assert t.request["kind"] == "InputSelectTargets"
        t.choose("card:999999", reject=True)
        t.choose("cancel")
        assert before == t.own
        t.choose(src)
        t.choose(key(ally))
        assert next(c for c in t.own["battlefield"] if key(c)==src)["tapped"]
        main(t, turn)
        if kind == "harrier":
            assert permanent(t.own, body)["tapped"]
        else:
            assert permanent(t.own, body)["power"] == ally["power"]+1
            main(t, turn+2)
            assert permanent(t.own, body)["power"] == ally["power"]
