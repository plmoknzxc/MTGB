"""End-to-end MTGB selection, library order, confidentiality and energy checks."""
from arrange_smoke import private
from land_smoke import table
from catalog import safe_family


def cast(t, name, lands):
    for i in range(lands):
        t.forward(lambda: t.seat == t.first and t.view["turn"] == 2*i+1 and t.view["phase"] == "MAIN1")
        t.use("hand", "Island")
    t.use("hand", name)


def dig(first, name, mana, shown, take, mill=False):
    with table({"Island": 36, name: 24}, first) as t:
        cast(t, name, mana)
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        private(t)
        before = t.own
        req = t.request
        assert first == t.seat and req["maxCount"] == req["minCount"] == take
        assert req["message"] == f"从牌库顶的 {shown} 张牌中选择 {take} 张加入手牌。"
        opts = req["options"]
        assert len(opts) == shown
        assert all(o["card"]["zone"] == "Library" and o["card"]["ownerSeat"] == first for o in opts)
        t.choose("ok", reject=True)
        t.choose("card:"+str(before["hand"][0]["id"]), reject=True)
        t.choose(opts[0]["id"])
        t.choose(opts[0]["id"])
        assert req["options"] == t.request["options"]
        for o in opts[-take:]:
            t.choose(o["id"])
        t.choose("ok", reject=True, stale=req["requestId"])
        t.choose("ok")
        private(t)
        assert t.own["handCount"] == before["handCount"] + take
        assert sorted(o["card"]["printingKey"] for o in opts[-take:]) == sorted(
            c["printingKey"] for c in t.own["hand"] if c not in before["hand"])
        if mill:
            assert t.own["libraryCount"] == before["libraryCount"] - shown
            assert not t.own["libraryCards"]
            yard = t.own["graveyardCards"]
            assert yard[-1]["name"] == name
            assert sorted(c["printingKey"] for c in yard[:-1]) == sorted(
                o["card"]["printingKey"] for o in opts[:-take])
            return

        order = opts[:-take]
        if len(order) > 1:
            assert t.seat == first and t.request["kind"] == "OrderCards"
            assert t.request["message"].endswith("Closest to bottom")
            assert [o["id"] for o in order] == list(t.options)
            t.choose("confirm-cards", reject=True)
            t.choose(opts[-1]["id"], reject=True)
            order = order[1:]+order[:1]
            for o in order:
                t.choose(o["id"])
            t.choose(order[0]["id"])
            t.choose("confirm-cards", reject=True)
            t.choose(order[0]["id"])
            order = order[1:]+order[:1]
            places = {o["id"]: o["order"] for o in t.request["options"] if o.get("selected")}
            assert places == {o["id"]: i for i,o in enumerate(order,1)}
            t.choose("confirm-cards")
        private(t)
        size = before["libraryCount"] - take
        assert t.own["libraryCount"] == size
        known = t.own["libraryCards"]
        assert {o["position"]:o["card"]["printingKey"] for o in known} == {
            size-i:o["card"]["printingKey"] for i,o in enumerate(order)}
        assert t.request["kind"] == "InputPassPriority"


def ai_picks(first):
    with table({"Island":60}, first, opponent={"Island":36, "Flow State":24}, ai=True) as t:
        def finished():
            private(t)
            assert t.seat == first and t.request["kind"] != "OrderCards"
            return len(t.opp["graveyardCards"]) >= 3

        t.forward(finished)
        assert t.opp["graveyard"] == ["Flow State"] * 3
        assert t.opp["libraryCount"] == 46


def energy(first):
    with table({"Island":36, "Tune the Narrative":24}, first) as t:
        cast(t, "Tune the Narrative", 1)
        size = t.own["libraryCount"]
        assert not t.own["counters"]
        t.forward(lambda: bool(t.own["counters"]))
        for v in t.frame["views"]:
            assert v["players"][first-1]["counters"] == [{"kind":"ENERGY","label":"能量","count":2}]
            assert not v["players"][2-first]["counters"]
        assert t.own["libraryCount"] == size-1 and t.request["kind"] == "InputPassPriority"


if __name__ == "__main__":
    rule = "Look at the top five cards of your library. Put two of them into your hand and the rest on the bottom of your library in any order."
    script = ("Name:Stock Up\nManaCost:2 U\nTypes:Sorcery\nA:SP$ Dig | DigNum$ 5 | ChangeNum$ 2 | "
              "DestinationZone$ Hand | DestinationZone2$ Library | SpellDescription$ " + rule + "\nOracle:" + rule)
    assert safe_family(script)
    for bad in ("DigNum$ 6", "Optional$ True | DigNum$ 5", "LibraryPosition2$ 0 | DigNum$ 5"):
        assert not safe_family(script.replace("DigNum$ 5", bad))
    for first in (1,2):
        ai_picks(first)
        energy(first)
        dig(first, "Stock Up", 3, 5, 2)
        dig(first, "Flow State", 2, 3, 1)
        dig(first, "Strategic Planning", 2, 3, 1, True)
        dig(first, "Sleight of Hand", 1, 2, 1)
        print("PASS two-seat private library picks, bottom order, graveyard and energy", first)
