"""Two real seats. Both can replicate, with a spell and its trigger on the stack."""
from land_smoke import table, KEYS
from counter_smoke import main, cast_from_hand
from variable_smoke import numeric

SPELL = "Consign to Memory"


def key(item):
    return "stack:" + str(item["id"])


def play(first, respond):
    islands = 30 if first == 1 else 22
    with table({"Island": islands, "Ornithopter": 45-islands, SPELL: 15}, first,
               opponent={"Island": 30, SPELL: 30}) as t:
        for i in range(1, 6):
            main(t, i)
            cast_from_hand(t, "Island")
        cast_from_hand(t, "Ornithopter")
        target, = t.view["stackItems"]
        before = t.own
        for stop in ("number", "target", None):
            cast_from_hand(t, SPELL)
            numeric(t, 2, True)
            assert "复制次数" in t.request["message"]
            if stop != "number":
                t.choose("choice:2")
                assert set(t.options) == {key(target), "cancel"}
            if stop:
                t.choose("cancel")
                assert t.own == before
        t.choose(key(target))
        trigger, spell, original = t.view["stackItems"]
        assert trigger["kind"] == "trigger" and "复制此咒语2次" in trigger["description"]
        assert trigger["id"] != spell["id"] and trigger["source"]["id"] == spell["source"]["id"]
        assert spell["targets"][0]["stackId"] == original["id"]
        assert all(c["tapped"] for c in t.own["battlefield"])
        if respond:
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, SPELL)
            numeric(t, 1, True)
            t.choose("choice:1")
            assert set(t.options) == {key(trigger), key(original), "cancel"}
            t.choose(key(spell), reject=True)
            t.choose(key(trigger))
            t.forward(lambda: t.request["kind"] == "InputSelectTargets")
            assert t.request["sourceCard"]["printingKey"] == KEYS[SPELL]
            assert set(t.options) == {key(trigger), key(original)}
            t.choose("cancel", reject=True)
            t.choose(key(trigger))
            top, other = t.view["stackItems"][:2]
            assert top["targets"][0]["stackId"] == trigger["id"] == other["targets"][0]["stackId"]
            t.forward(lambda: t.view["stackCount"] == 3)
            assert t.view["stackItems"][0]["targets"][0]["leftZone"]
        else:
            t.forward(lambda: t.view["stackCount"] == 4)
            copies = t.view["stackItems"][:2]
            assert len({s["id"] for s in t.view["stackItems"]}) == 4
            for c in copies:
                assert c["source"]["printingKey"] == KEYS[SPELL]
                assert not c["castFrom"] and c["targets"] == spell["targets"]
        t.forward(lambda: not t.view["stackCount"])
        assert sorted(t.own["graveyard"]) == [SPELL, "Ornithopter"]
        assert t.opp["graveyard"] == ([SPELL] if respond else [])


if __name__ == "__main__":
    for seat in (1, 2):
        for response in (False, True):
            play(seat, response)
            print("PASS replicate", seat, response)
