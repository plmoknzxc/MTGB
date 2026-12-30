"""Exercise both hand modes and the public reveal across actual SA seats."""
from land_smoke import table
from search_smoke import candidates


def menu(t, name, normal):
    source = t.use("hand", name)
    assert t.request["kind"] == "dialog" and t.request["sourceCard"] == source
    options = t.request["options"]
    assert options[-1]["id"] == "cancel" and len(options) == 2 + int(normal)
    if normal:
        assert options[0]["castingFace"] == source
    assert options[-2]["faceKind"] == "activation" and "弃掉此牌" in options[-2]["label"]
    return options[-2]["id"]


def search(first, take, ai=False):
    with table({"Island": 30, "Lórien Revealed": 30}, first, ai=ai) as t:
        t.use("hand", "Island")
        before = t.own
        menu(t, "Lórien Revealed", False)
        stale = t.request["requestId"]
        t.choose("cancel")
        assert before == t.own
        key = menu(t, "Lórien Revealed", False)
        t.choose(key, reject=True, stale=stale)
        t.choose(key)
        assert t.own["battlefield"][0]["tapped"]
        assert t.own["graveyard"] == ["Lórien Revealed"]
        item, = t.view["stackItems"]
        assert item["kind"] == "ability" and "海岛" in item["description"] and "手上" in item["description"]
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        picks = candidates(t)
        assert {o["card"]["name"] for o in picks} == {"Island"}
        previous = t.own["hand"]
        if take:
            t.choose(picks[0]["id"])
        t.choose("ok")
        if take and not ai:
            assert t.seat != first and t.request["kind"] == "RevealCards"
            shown, = t.request["previewCards"]
            assert shown["name"] == "Island" and shown in t.own["hand"] and shown not in previous
            t.choose("ok", reject=True)
            t.choose("confirm-cards")
        assert t.request["kind"] == "InputPassPriority"
        assert len(t.own["hand"]) == len(previous)+int(take)
        assert t.own["libraryCount"] == before["libraryCount"]-int(take)


def land(first):
    with table({"Island": 30, "Ash Barrens": 30}, first) as t:
        t.use("hand", "Ash Barrens")
        assert t.own["battlefield"][0]["name"] == "Ash Barrens"
        t.use("battlefield", "Ash Barrens")
        assert "undo-mana" in t.options
        menu(t, "Ash Barrens", False)
        t.choose("cancel")
        t.choose("undo-mana")
        assert not t.own["battlefield"][0]["tapped"]


def alternate(first):
    with table({"Forest": 30, "Ash Barrens": 30}, first) as t:
        t.use("hand", "Forest")
        t.forward(lambda: t.view["turn"] == 3 and t.view["phase"] == "MAIN1" and t.seat == first)
        menu(t, "Ash Barrens", True)
        t.choose("choice:0")
        assert len(t.own["battlefield"]) == 2 and not t.own["graveyard"]
    with table({"Forest": 30, "Wilt": 30}, first, opponent={"Sol Ring": 30, "Island": 30}) as t:
        t.use("hand", "Forest")
        t.forward(lambda: t.view["turn"] == 2 and t.seat != first and t.view["phase"] == "MAIN1")
        for name in ("Island", "Sol Ring"):
            hand = t.frame["views"][2-first]["players"][2-first]["hand"]
            t.choose("card:"+str(next(c["id"] for c in hand if c["name"] == name)))
        t.forward(lambda: t.view["turn"] == 3 and t.view["phase"] == "MAIN1" and t.seat == first)
        t.use("hand", "Forest")
        before = t.own
        menu(t, "Wilt", True)
        t.choose("choice:0")
        assert t.request["kind"] == "InputSelectTargets"
        t.choose("cancel")
        assert t.own == before
        menu(t, "Wilt", True)
        t.choose("choice:0")
        target, = [k for k in t.options if k.startswith("card:")]
        t.choose(target)
        assert t.view["stackItems"][0]["kind"] == "spell"
        t.forward(lambda: not t.view["stackItems"])
        assert t.opp["graveyard"] == ["Sol Ring"]


def life(first):
    with table({"Street Wraith": 60}, first) as t:
        before = t.own
        menu(t, "Street Wraith", False)
        t.choose("cancel")
        assert t.own == before
        t.choose(menu(t, "Street Wraith", False))
        assert t.own["life"] == 18 and t.own["handCount"] == 6
        assert t.view["stackItems"][0]["description"] == "抓一张牌。"
        t.forward(lambda: not t.view["stackItems"])
        assert t.own["handCount"] == 7 and t.own["libraryCount"] == before["libraryCount"]-1


if __name__ == "__main__":
    for first in (1, 2):
        alternate(first)
        life(first)
        land(first)
        for take in (False, True):
            search(first, take)
        search(first, True, True)
    print("SA cycling, land play, cancel, stale choice, search and reveal passed on both seats")
