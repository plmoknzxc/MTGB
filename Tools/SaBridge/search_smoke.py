"""Drive searches, untargeted returns and private choices through the two-seat SA process."""
from collections import Counter

from land_smoke import KEYS, table


def candidates(t):
    assert t.request["kind"] == "InputSelectCardsFromList"
    assert t.request["selectionPurpose"] == "librarySearch" and t.seat == t.first
    assert t.request["minCount"] == 0 and "搜寻" in t.request["message"]
    assert "ok" in t.options
    picks = [o for o in t.request["options"] if "card" in o]
    assert all(o["id"] == "card:"+str(o["card"]["id"]) and o["card"]["zone"] == "Library"
               and o["card"]["ownerSeat"] == t.first for o in picks)
    assert all(not p.get("reviewLibrary") and not p.get("libraryCards")
               for view in t.frame["views"] for p in view["players"])
    return picks


def fetch(first, take):
    with table({"Flooded Strand": 22, "Plains": 10, "Island": 10,
                "Breeding Pool": 10, "Forest": 8}, first) as t:
        t.use("hand", "Flooded Strand")
        t.use("battlefield", "Flooded Strand")
        assert t.own["life"] == 19 and t.own["graveyard"] == ["Flooded Strand"]
        item, = t.view["stackItems"]
        assert item["kind"] == "ability" and "平原或海岛" in item["description"]
        assert not item["targets"] and "undo-mana" not in t.options
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        picks = candidates(t)
        assert {o["card"]["name"] for o in picks} == {"Island", "Plains", "Breeding Pool"}
        assert t.request["maxCount"] == 1
        assert [(o["label"], o["card"]["id"]) for o in picks] == sorted(
            (o["label"], o["card"]["id"]) for o in picks)
        size = t.own["libraryCount"]
        chosen = next(o for o in picks if o["card"]["name"] == "Breeding Pool")
        t.choose("card:" + str(t.own["hand"][0]["id"]), reject=True)
        if take:
            before = t.request["requestId"]
            t.choose(chosen["id"])
            t.choose("ok", reject=True, stale=before)
            assert t.request["selectedCount"] == 1 and candidates(t)[0]["selected"]
        t.choose("ok")
        if take:
            assert t.request["kind"] == "InputConfirm" and "滋生之池" in t.request["message"]
            t.choose("yes")
            assert t.own["life"] == 17 and not t.own["battlefield"][0]["tapped"]
            assert t.own["battlefield"][0]["printingKey"] == KEYS["Breeding Pool"]
        else:
            assert t.own["life"] == 19 and not t.own["battlefield"]
        assert t.own["libraryCount"] == size-int(take)
        assert "undo-mana" not in t.options and t.request["kind"] == "InputPassPriority"


def double(first, count):
    with table({"Forest": 35, "Island": 8, "Explosive Vegetation": 17}, first) as t:
        for _ in range(8):
            t.use("hand", "Forest")
            if any("card:"+str(c["id"]) in t.options and c["name"] == "Explosive Vegetation"
                   for c in t.own["hand"]):
                break
            turn = t.view["turn"]
            t.forward(lambda: t.view["turn"] > turn and t.seat == first and
                      t.view["turnSeat"] == first and t.view["phase"] == "MAIN1")
        t.use("hand", "Explosive Vegetation")
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        picks = candidates(t)
        assert t.request["maxCount"] == 2
        size = t.own["libraryCount"]
        before = len(t.own["battlefield"])
        t.choose(picks[-1]["id"])
        t.choose(picks[-1]["id"])
        assert not t.request["selectedCount"]
        for o in picks[:count]:
            t.choose(o["id"])
        if count == 2:
            t.choose(picks[2]["id"], reject=True)
        t.choose("ok")
        assert t.own["libraryCount"] == size-count and len(t.own["battlefield"]) == before+count
        assert all(c["tapped"] for c in t.own["battlefield"][before:])


def empty(first):
    with table({"Evolving Wilds": 60}, first) as t:
        t.use("hand", "Evolving Wilds")
        t.use("battlefield", "Evolving Wilds")
        t.forward(lambda: not t.view["stackCount"])
        assert t.request["kind"] == "InputPassPriority" and not t.own["battlefield"]


def ai_fetch(first):
    for life, target in ((20, "Island"), (1, "Island"), (20, "Mountain")):
        with table({"Island": 60}, first, life=life,
                   opponent={"Flooded Strand": 51, target: 9}, ai=True) as t:
            while t.view["turn"] < 5:
                assert t.seat == first and t.request.get("selectionPurpose") != "librarySearch"
                if "ok" not in t.options:
                    assert t.request["kind"] == "InputSelectCardsFromList"
                    t.choose(next(o["id"] for o in t.request["options"] if not o.get("selected")))
                else:
                    t.choose("ok")
            paid = t.opp["graveyard"].count("Flooded Strand")
            assert paid + t.opp["life"] == life
            assert paid + sum(c["name"] == "Flooded Strand" for c in t.opp["battlefield"]) > 0
            if life > 1 and target == "Island":
                assert 0 < paid <= sum(c["name"] == target for c in t.opp["battlefield"])
            else:
                assert paid == 0


def ranger(first, selection):
    from counter_smoke import main
    with table({"Forest": 35, "Sylvan Ranger": 25}, first) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Forest")
        t.use("hand", "Sylvan Ranger")
        t.choose("ok")
        t.choose("ok")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "trigger" and item["source"]["name"] == "Sylvan Ranger"
            assert "你可以从你的牌库中搜寻一张基本地牌" in item["description"]
        t.forward(lambda: t.request["kind"] == "InputConfirm")
        assert t.seat == first and "是否从你的牌库中搜寻" in t.request["message"]
        size, hand = t.own["libraryCount"], len(t.own["hand"])
        t.choose("no" if selection == "decline" else "yes")
        if selection != "decline":
            picks = candidates(t)
            assert picks and all(o["card"]["name"] == "Forest" for o in picks)
            assert t.request["maxCount"] == 1
            if selection == "take":
                t.choose(picks[0]["id"])
                t.choose(picks[1]["id"], reject=True)
            t.choose("ok")
        if selection == "take":
            assert t.seat != first and t.request["kind"] == "RevealCards"
            shown, = t.request["previewCards"]
            assert shown["name"] == "Forest" and shown["id"] in {c["id"] for c in t.own["hand"]}
            assert set(t.options) == {"confirm-cards"}
            t.choose("confirm-cards")
        assert t.request["kind"] == "InputPassPriority" and t.view["stackCount"] == 0
        assert (t.own["libraryCount"], len(t.own["hand"])) == (size-int(selection == "take"), hand+int(selection == "take"))


def entry_search(first, name, accept=True):
    # Trigger with a second creature in play. With just the source on the
    # battlefield the engine can resolve a mandatory return without a picker.
    land = "Island" if name == "Shrieking Drake" else "Plains"
    order = ["Ornithopter", land, land, name] + ["Forest"] * 55 + ["Swamp"]
    with table(Counter(order), first, main_order=order) as t:
        t.use("hand", land)
        t.use("hand", "Ornithopter")
        t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1" and t.view["turn"] == 3)
        t.use("hand", land)
        t.use("hand", name)
        t.forward(lambda: t.request["kind"] in ("InputSelectCardsFromList", "InputConfirm"))
        assert t.seat == first and t.own["libraryCount"] == 52
        if name == "Dune Mover":
            assert t.request["kind"] == "InputConfirm" and "基本地牌" in t.request["message"]
            t.choose("yes" if accept else "no")
            if accept:
                picks = candidates(t)
                assert len(picks) == 52 and t.request["maxCount"] == 1
                swamp, = [o for o in picks if o["card"]["name"] == "Swamp"]
                t.choose(swamp["id"])
                t.choose("ok")
                assert t.request["kind"] == "RevealCards" and t.seat == 3-first
                shown, = t.request["previewCards"]
                assert shown["name"] == "Swamp" and shown["ownerSeat"] == first
                t.choose("confirm-cards")
        else:
            assert t.request["kind"] == "InputSelectCardsFromList"
            assert t.request.get("selectionPurpose") != "librarySearch"
            assert t.request["minCount"] == t.request["maxCount"] == 1
            assert "ok" not in t.options
            picks = [o for o in t.request["options"] if "card" in o]
            assert {o["card"]["name"] for o in picks} == {name, "Ornithopter"}
            assert all(o["card"]["zone"] == "Battlefield" for o in picks)
            pilot = next(o["id"] for o in picks if o["card"]["name"] == "Ornithopter")
            t.choose(pilot)
            t.choose(pilot)
            assert "ok" not in t.options
            t.choose(pilot)
            t.choose("ok")
            assert any(c["name"] == "Ornithopter" for c in t.own["hand"])
            assert all(c["name"] != "Ornithopter" for c in t.own["battlefield"])
        assert t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]
        assert any(c["name"] == name for c in t.own["battlefield"])
        assert t.own["libraryCount"] == 52
        if name == "Dune Mover":
            assert all(c["name"] != "Swamp" for c in t.own["hand"])
            t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1" and t.view["turn"] == 5)
            assert any(c["name"] == "Swamp" for c in t.own["hand"]) == accept


def return_three(first):
    # Two namesakes must still be individually selectable, whereas lands
    # and the opponent's battlefield must not be offered.
    order = ["Ornithopter", "Memnite", "Ornithopter", "Dust Elemental"] + ["Plains"] * 56
    with table(Counter(order), first, main_order=order) as t:
        for turn in (1, 3, 5, 7):
            t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1" and t.view["turn"] == turn)
            t.use("hand", "Plains")
            if turn == 1:
                for name in order[:3]:
                    t.use("hand", name)
                    t.forward(lambda: t.seat == first and not t.view["stackCount"])
        before = Counter(c["name"] for c in t.own["hand"])
        t.use("hand", "Dust Elemental")
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.seat == first and t.request.get("selectionPurpose") != "librarySearch"
        assert t.request["minCount"] == t.request["maxCount"] == 3
        picks = [o for o in t.request["options"] if "card" in o]
        assert Counter(o["card"]["name"] for o in picks) == Counter(order[:4])
        for pick in picks:
            assert pick["card"]["zone"] == "Battlefield"
            if pick["card"]["name"] != "Dust Elemental":
                assert "ok" not in t.options
                t.choose(pick["id"])
        t.choose("ok")
        assert not t.view["stackCount"]
        assert any(c["name"] == "Dust Elemental" for c in t.own["battlefield"])
        assert Counter(c["name"] for c in t.own["hand"]) == before - Counter(["Dust Elemental"]) + Counter(order[:3])


def private_search(first):
    # An unrestricted tutor must not acquire the public reveal used by
    # Dune Mover. Table.read also verifies remote hands on every frame.
    order = ["Demonic Tutor", "Swamp", "Swamp"] + ["Forest"] * 56 + ["Mountain"]
    with table(Counter(order), first, main_order=order) as t:
        t.use("hand", "Swamp")
        t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1" and t.view["turn"] == 3)
        t.use("hand", "Swamp")
        t.use("hand", "Demonic Tutor")
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.seat == first and t.request["selectionPurpose"] == "librarySearch"
        assert "ok" not in t.options and t.own["libraryCount"] == 52
        assert all(not p.get("reviewLibrary") and not p.get("libraryCards")
                   for v in t.frame["views"] for p in v["players"])
        mountain, = [o for o in t.request["options"] if o.get("card", {}).get("name") == "Mountain"]
        t.choose(mountain["id"])
        t.choose("ok")
        assert t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]
        assert t.own["libraryCount"] == 51 and any(c["name"] == "Mountain" for c in t.own["hand"])


def ai_ranger(first):
    with table({"Island": 60}, first, opponent={"Forest": 35, "Sylvan Ranger": 25}, ai=True) as t:
        while t.view["turn"] <= 6:
            assert t.seat == first and t.request.get("selectionPurpose") != "librarySearch"
            if t.request["kind"] == "RevealCards":
                card, = t.request["previewCards"]
                assert card["ownerSeat"] == 3-first and card["name"] == "Forest"
                t.choose("confirm-cards")
                return
            t.choose("ok" if "ok" in t.options else next(o["id"] for o in t.request["options"] if not o.get("selected")))
        raise AssertionError("AI failed to search")


if __name__ == "__main__":
    for seat in (1, 2):
        for creature in ("Shrieking Drake", "Whitemane Lion", "Dune Mover"):
            entry_search(seat, creature)
        entry_search(seat, "Dune Mover", accept=False)
        return_three(seat)
        private_search(seat)
        print("PASS single and triple returns, library top reveal, decline and private tutor", seat)
        for selection in ("decline", "fail", "take"):
            ranger(seat, selection)
        ai_ranger(seat)
        for take in (True, False):
            fetch(seat, take)
        for count in (0, 1, 2):
            double(seat, count)
        empty(seat)
        ai_fetch(seat)
        print("PASS fetch, shock payment, fail to find, invalid choices and double search", seat)
