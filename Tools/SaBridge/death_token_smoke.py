"""The trigger order, stack and token art source must refer to the same dead object."""
from counter_smoke import main
from delve_smoke import submit
from land_smoke import KEYS, table
from pump_smoke import resolve
from token_smoke import tokens

TRAVELER = "Doomed Traveler"
CAT = "Garrison Cat"
WRATH = "Wrath of God"
EXPECTED = {
    TRAVELER: ("Spirit Token", "派出1个1/1白色精怪衍生生物，且具有飞行。"),
    CAT: ("Human Soldier Token", "派出1个1/1白色人类／士兵衍生生物。"),
}


def simultaneous(first):
    deck = ({"Plains": 30, TRAVELER: 3, CAT: 12, WRATH: 15} if first == 1
            else {"Plains": 29, TRAVELER: 16, CAT: 2, WRATH: 13})
    with table(deck, first) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", "Plains")
            if turn <= 3:
                t.use("hand", TRAVELER if turn == 1 else CAT)
                resolve(t)
        before = {c["name"]: c["id"] for c in t.own["battlefield"] if c["name"] in EXPECTED}
        t.use("hand", WRATH)
        t.choose("ok")
        t.choose("ok")
        assert t.request["kind"] == "OrderAbilities" and t.seat == first
        abilities = [o["ability"] for o in t.request["options"] if "ability" in o]
        assert len(abilities) == 2 and {a["source"]["name"] for a in abilities} == set(EXPECTED)
        for a in abilities:
            name = a["source"]["name"]
            assert a["source"]["id"] == before[name] and a["description"] == EXPECTED[name][1]
        submit(t, [1, 1], reject=True)
        if first == 1:
            abilities.reverse()
        order = [a["source"]["name"] for a in abilities]
        submit(t, [a["id"] for a in abilities])
        for done in range(3):
            for view in t.frame["views"]:
                owner = view["players"][first-1]
                assert not tokens(view["players"][2-first])
                assert not any(c["id"] in before.values() for c in owner["battlefield"])
                assert set(EXPECTED) <= set(owner["graveyard"])
                assert [s["source"]["id"] for s in view["stackItems"]] == [before[n] for n in order[done:]]
                for s in view["stackItems"]:
                    name = s["source"]["name"]
                    assert s["kind"] == "trigger" and s["source"]["printingKey"] == KEYS[name]
                    assert s["description"] == EXPECTED[name][1]
                created = tokens(owner)
                assert len(created) == done
                assert {(c["tokenSourcePrintingKey"], c["name"]) for c in created} == {
                    (KEYS[n], EXPECTED[n][0]) for n in order[:done]}
            if done < 2:
                t.choose("ok")
                t.choose("ok")


if __name__ == "__main__":
    for seat in (1, 2):
        simultaneous(seat)
        print("PASS simultaneous death triggers, independent order and token identity", seat)
