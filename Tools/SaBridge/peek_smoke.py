"""Private top cards, activation costs and a delayed draw across both seats."""
from activated_smoke import activate
from counter_smoke import cast_from_hand
from delve_smoke import submit
from land_smoke import table
from static_smoke import main

BAUBLE = "Mishra's Bauble"


def no_leak(t):
    other = t.frame["views"][2 - t.first]
    assert all(not p["libraryCards"] for p in other["players"])
    assert not other["players"][t.first - 1]["hand"]


def preview(t, owner, count, expected=("Forest",)):
    for _ in range(8):
        no_leak(t)
        if t.request["kind"] == "RevealCards":
            break
        assert t.request["kind"] == "InputPassPriority" and t.view["stackCount"], t.request["kind"]
        t.choose("ok")
    assert t.seat == t.first and t.request["kind"] == "RevealCards"
    assert t.request["message"] == ("检视你的牌库顶" if owner == t.first else "检视对手的牌库顶")
    cards = t.request["previewCards"]
    assert len(cards) == count
    known = t.view["players"][owner - 1]["libraryCards"]
    assert [r["position"] for r in known] == list(range(1, count + 1))
    assert [r["card"] for r in known] == cards
    assert all(not r["publicInfo"] and r["card"]["zone"] == "Library" for r in known)
    assert len({c["id"] for c in cards}) == count
    if owner != t.first:
        assert all(c["name"] in expected for c in cards)
    assert set(t.options) == {"confirm-cards"}
    t.choose("ok", reject=True)
    t.choose("confirm-cards")
    no_leak(t)
    assert t.view["players"][owner - 1]["libraryCards"] == known
    return cards


def bauble(first, owner):
    with table({BAUBLE: 60}, first, opponent={"Forest": 60}) as t:
        t.use("hand", BAUBLE)
        main(t, 1)
        activate(t, BAUBLE, "检视目标牌手的牌库顶牌", {"player:1", "player:2"}, f"player:{owner}")
        preview(t, owner, 1)
        assert len(t.own["hand"]) == 6
        t.forward(lambda: t.view["turn"] == 2)
        no_leak(t)
        assert t.view["phase"] == "UPKEEP" and len(t.own["hand"]) == 6
        for view in t.frame["views"]:
            trigger, = view["stackItems"]
            assert trigger["kind"] == "trigger" and trigger["controllerSeat"] == first
            assert trigger["source"]["name"] == BAUBLE and trigger["description"] == "抓一张牌。"
        t.forward(lambda: not t.view["stackCount"])
        assert t.view["phase"] == "UPKEEP" and len(t.own["hand"]) == 7
        no_leak(t)
        t.forward(lambda: t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        assert not any(p["libraryCards"] for p in t.view["players"])
        main(t, 3)
        assert len(t.own["hand"]) == 8


def pair(first):
    with table({BAUBLE: 60}, first) as t:
        sources = set()
        for _ in range(2):
            t.use("hand", BAUBLE)
            main(t, 1)
            sources.add(t.use("battlefield", BAUBLE)["id"])
            t.choose(f"player:{first}")
            preview(t, first, 1)
            main(t, 1)
        t.forward(lambda: t.view["turn"] == 2)
        assert t.request["kind"] == "OrderAbilities" and t.seat == first
        abilities = [o["ability"] for o in t.request["options"] if "ability" in o]
        assert len(abilities) == len(sources) == 2
        assert {a["source"]["id"] for a in abilities} == sources
        assert all(a["description"] == "抓一张牌。" for a in abilities)
        submit(t, [1, 1], reject=True)
        submit(t, [2, 1])
        for remaining in (2, 1, 0):
            t.forward(lambda: t.view["stackCount"] == remaining)
            assert t.view["phase"] == "UPKEEP" and len(t.own["hand"]) == 7 - remaining
            no_leak(t)
            for view in t.frame["views"]:
                assert [s["source"]["id"] for s in view["stackItems"]] == [
                    a["source"]["id"] for a in reversed(abilities[:remaining])]
        main(t, 3)
        assert len(t.own["hand"]) == 8


def bot(first):
    with table({"Forest": 60}, first, opponent={BAUBLE: 60}, ai=True) as t:
        peak = 0
        for _ in range(100):
            assert t.seat == first and t.request["kind"] != "RevealCards"
            assert not any(p["libraryCards"] for p in t.view["players"])
            if t.view["turn"] == 3:
                peak = max(peak, t.view["stackCount"])
                if t.view["phase"] == "MAIN1":
                    assert peak == t.opp["handCount"] == len(t.opp["graveyard"]) == 8
                    return
            t.choose("ok")
        raise AssertionError("AI stalled on simultaneous delayed triggers")


def creature(first, name, land, n):
    with table({land: 30, name: 30}, first, opponent={"Forest": 60}) as t:
        t.use("hand", land)
        t.use("hand", name)
        main(t, 3)
        t.use("hand", land)
        t.use("battlefield", name)
        t.choose(f"player:{3-first}")
        preview(t, 3-first, n)
        main(t, 5)
        no_leak(t)
        assert len(t.opp["libraryCards"]) == n - 1


def stifle(first, delayed):
    with table({BAUBLE: 60}, first, opponent={"Island": 30, "Stifle": 30}) as t:
        t.use("hand", BAUBLE)
        t.forward(lambda: t.view["turn"] == 2 and t.view["phase"] == "MAIN1" and t.seat != first)
        cast_from_hand(t, "Island")
        main(t, 3)
        before = len(t.own["hand"])
        t.use("battlefield", BAUBLE)
        t.choose(f"player:{3-first}")
        if delayed:
            preview(t, 3-first, 1, ("Island", "Stifle"))
            t.forward(lambda: t.view["turn"] == 4)
        t.forward(lambda: t.seat != first)
        item, = t.view["stackItems"]
        assert item["kind"] == ("trigger" if delayed else "ability")
        cast_from_hand(t, "Stifle")
        t.choose("stack:" + str(item["id"]))
        for _ in range(50):
            no_leak(t)
            assert t.request["kind"] != "RevealCards"
            if not delayed:
                assert not t.opp["libraryCards"]
                assert all(s["kind"] != "trigger" for s in t.view["stackItems"])
            if t.view["turn"] == 4 and t.view["phase"] == "MAIN1":
                break
            t.choose("ok")
        else:
            raise AssertionError("did not pass the next upkeep")
        assert len(t.own["hand"]) == before and not t.opp["libraryCards"]
        assert t.own["graveyard"] == [BAUBLE] and t.opp["graveyard"] == ["Stifle"]


if __name__ == "__main__":
    for seat in (1, 2):
        for target in (1, 2):
            bauble(seat, target)
        pair(seat)
        bot(seat)
        creature(seat, "Orcish Spy", "Mountain", 3)
        creature(seat, "Rootwater Mystic", "Island", 1)
        stifle(seat, False)
        stifle(seat, True)
    print("PASS private previews, target choice, visibility, position updates and delayed draw")
