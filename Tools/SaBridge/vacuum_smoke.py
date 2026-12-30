"""Two-seat stack targeting and linked exile across zone changes."""
from land_smoke import table, KEYS
from static_smoke import main, permanent

VAC = "Ghost Vacuum"
BEAR = "Grizzly Bears"
MILL = "Tome Scour"


def ability(t, options):
    c = t.use("battlefield", VAC)
    assert t.request["kind"] == "dialog" and t.request["message"] == "getAbilityToPlay"
    assert t.request["sourceCard"] == c
    assert set(t.options) == {"choice:"+str(i) for i in options} | {"cancel"}, t.options


def play(side):
    pool = {VAC:10, "Island":40, MILL:10} if side == 1 else {"Island":40, VAC:10, MILL:10}
    with table(pool, side, opponent={BEAR:60}) as t:
        t.use("hand", "Island")
        t.use("hand", VAC)
        main(t, 1)
        vac = permanent(t.own, VAC)
        assert "card:"+str(vac["id"]) not in t.options
        main(t, 3)
        t.use("hand", "Island")
        t.use("hand", MILL)
        t.choose("player:"+str(3-side))
        main(t, 3)
        before = t.own
        ability(t, [0])
        t.choose("choice:1", reject=True)
        t.choose("cancel")
        assert t.own == before
        ability(t, [0])
        t.choose("choice:0")
        assert t.request["kind"] == "InputSelectTargets" and "坟墓场" in t.request["message"]
        cards = [o["card"] for o in t.request["options"] if "card" in o]
        assert all(c["zone"] == "Graveyard" for c in cards)
        assert sorted(c["id"] for c in cards) == sorted(
            c["id"] for c in t.own["graveyardCards"] + t.opp["graveyardCards"])
        count = len(t.opp["graveyardCards"])
        target = t.opp["graveyardCards"][2]
        key = "card:"+str(target["id"])
        stale = t.request["requestId"]
        t.choose("cancel")
        assert t.own == before
        ability(t, [0])
        t.choose("choice:0")
        t.choose(key, stale=stale, reject=True)
        t.choose(key)
        entry, = t.view["stackItems"]
        assert entry["kind"] == "ability" and "放逐" in entry["description"]
        assert entry["targets"][0]["card"] == target
        main(t, 3)
        assert len(t.opp["graveyardCards"]) == count-1 and t.own["graveyard"] == [MILL]
        assert [c["name"] for c in t.opp["exileCards"]] == [BEAR]
        assert permanent(t.own,VAC)["tapped"]
        for turn in range(5,12,2):
            main(t, turn)
            t.use("hand", "Island")
        ability(t, [0,1])
        t.choose("choice:1")
        assert VAC in t.own["graveyard"] and "飞行指示物" in t.view["stackItems"][0]["description"]
        main(t,11)
        bear = permanent(t.own,BEAR)
        assert bear["ownerSeat"] == 3-side and bear["printingKey"] == KEYS[BEAR]
        assert bear["summoningSick"] and not t.opp["exileCards"]
        assert bear["power"] == bear["toughness"] == 1
        assert "Bear" in bear["currentType"] and "Spirit" in bear["currentType"]
        assert bear["originalType"] == "Creature Bear" and bear["basePower"] == bear["baseToughness"] == 2
        assert "FLYING" in bear["keywords"]
        assert bear["counters"] == [{"kind":"FLYING","label":"飞行","count":1}]


def bot(side):
    # The human discards at cleanup. The bot has several copies and must
    # leave a linked one untapped for the six-mana ability.
    with table({BEAR:60}, side, opponent={"Island":44, VAC:16}, ai=True) as t:
        for _ in range(500):
            target_ids = [target["id"] for entry in t.view["stackItems"]
                          if entry["source"]["name"] == VAC for target in entry["targets"]]
            assert len(set(target_ids)) == len(target_ids)
            if any(c["name"] == BEAR for c in t.opp["battlefield"]):
                bear = permanent(t.opp, BEAR)
                assert bear["ownerSeat"] == side and bear["power"] == 1
                assert "FLYING" in bear["keywords"]
                return
            assert t.view["turn"] <= 18, "bot failed to release exiled creatures"
            if t.request["kind"] == "InputSelectCardsFromList" and "ok" not in t.options:
                t.choose(next(o["id"] for o in t.request["options"] if not o.get("selected")))
            else:
                t.choose("ok")
        raise AssertionError("bot stalled")


if __name__ == "__main__":
    for seat in (1, 2):
        play(seat)
        bot(seat)
        print("PASS Ghost Vacuum, graveyard targets, control and flying", seat)
