"""Exercise paid, repeatable and targeted abilities through both seats of the SA worker."""
from land_smoke import KEYS, table
from static_smoke import main, permanent


def key(card):
    return f"card:{card['id']}"


def unavailable(t, source):
    assert t.seat == t.first and t.request["kind"] == "InputPassPriority"
    assert key(source) not in t.options
    t.choose(key(source), reject=True)


def stack(t, source, text, target=None):
    for view in t.frame["views"]:
        item = view["stackItems"][0]
        assert item["kind"] == "ability" and item["controllerSeat"] == t.first
        assert item["source"]["id"] == source["id"]
        assert item["source"]["printingKey"] == KEYS[source["name"]]
        assert item["description"] == text, item["description"]
        if target is None:
            assert not item["targets"]
        else:
            arrow, = item["targets"]
            assert f"{arrow['kind']}:{arrow['id']}" == target


def aim(t, source, cost, text, options, target):
    before = t.view["players"]
    t.choose(key(source))
    request = t.request
    assert request["kind"] == "InputSelectTargets" and request["abilityKind"] == "ability"
    assert request["sourceCardId"] == source["id"]
    assert request["abilityText"] == f"{cost}：{text}", request["abilityText"]
    assert set(t.options) == options | {"cancel"}
    t.choose("cancel")
    assert t.view["players"] == before and not t.view["stackCount"]
    t.choose(key(source))
    t.choose(target, stale=request["requestId"], reject=True)
    t.choose(target)
    stack(t, source, text, target)


def mill(first):
    name = "Millstone"
    with table({"Island": 40, name: 20}, first) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Island")
        t.use("hand", name)
        main(t, 3)
        source = permanent(t.own, name)
        unavailable(t, source)
        for turn, target in [(5, 3-first), (7, first)]:
            main(t, turn)
            before = [p["libraryCount"] for p in t.view["players"]]
            graves = [len(p["graveyard"]) for p in t.view["players"]]
            aim(t, source, "{2}，{T}", "目标牌手磨2张牌。", {"player:1", "player:2"}, f"player:{target}")
            assert all(c["tapped"] for c in t.own["battlefield"])
            assert [len(p["graveyard"]) for p in t.view["players"]] == graves
            unavailable(t, source)
            main(t, turn)
            before[target-1] -= 2
            graves[target-1] += 2
            for view in t.frame["views"]:
                assert [p["libraryCount"] for p in view["players"]] == before
                assert [len(p["graveyard"]) for p in view["players"]] == graves


def gain(first):
    name = "Fountain of Youth"
    with table({"Island": 40, name: 20}, first) as t:
        t.use("hand", name)
        main(t, 1)
        t.use("hand", "Island")
        source = permanent(t.own, name)
        unavailable(t, source)
        main(t, 3)
        t.use("hand", "Island")
        for turn, life in [(3, 20), (5, 21)]:
            main(t, turn)
            t.use("battlefield", name)
            stack(t, source, "你获得1点生命。")
            assert t.own["life"] == life and all(c["tapped"] for c in t.own["battlefield"])
            unavailable(t, source)
            main(t, turn)
            assert t.own["life"] == life + 1 and t.opp["life"] == 20


def draw(first):
    name = "Courier's Capsule"
    with table({"Island": 40, name: 20}, first) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Island")
        t.use("hand", name)
        main(t, 3)
        unavailable(t, permanent(t.own, name))
        main(t, 5)
        hand, library = t.own["handCount"], t.own["libraryCount"]
        source = t.use("battlefield", name)
        stack(t, source, "抓2张牌。")
        assert t.own["graveyard"] == [name] and t.own["handCount"] == hand
        assert all(c["tapped"] for c in t.own["battlefield"])
        unavailable(t, source)
        main(t, 5)
        assert t.own["handCount"] == hand + 2 and t.own["libraryCount"] == library - 2


def repeat(first):
    name = "Azure Mage"
    with table({"Island": 48, name: 12}, first) as t:
        for turn in range(1, 16, 2):
            main(t, turn)
            t.use("hand", "Island")
            if turn == 3:
                t.use("hand", name)
                main(t, turn)
                unavailable(t, permanent(t.own, name))
        hand = t.own["handCount"]
        for depth in (1, 2):
            source = t.use("battlefield", name)
            stack(t, source, "抓一张牌。")
            assert t.view["stackCount"] == depth and t.own["handCount"] == hand
            assert sum(c["tapped"] for c in t.own["battlefield"]) == depth * 4
        unavailable(t, source)
        t.forward(lambda: t.view["stackCount"] == 1)
        assert t.own["handCount"] == hand + 1
        main(t, 15)
        assert t.own["handCount"] == hand + 2 and not permanent(t.own, name)["tapped"]


def damage(first):
    name = "Seal of Fire"
    with table({"Mountain": 40, name: 20}, first) as t:
        t.use("hand", "Mountain")
        t.use("hand", name)
        main(t, 1)
        aim(t, permanent(t.own, name), "牺牲此结界", "对任意一个目标造成2点伤害。",
            {"player:1", "player:2"}, f"player:{3-first}")
        assert t.own["graveyard"] == [name] and t.opp["life"] == 20
        main(t, 1)
        assert t.opp["life"] == 18 and t.own["life"] == 20

    name = "Frostling"
    with table({"Mountain": 40, name: 20}, first) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Mountain")
            t.use("hand", name)
            main(t, turn)
        source, victim = [c for c in t.own["battlefield"] if c["name"] == name]
        aim(t, source, "牺牲此生物", "对目标生物造成1点伤害。", {key(source), key(victim)}, key(victim))
        assert t.own["graveyard"] == [name] and permanent(t.own, name)["id"] == victim["id"]
        main(t, 3)
        assert t.own["graveyard"] == [name, name]


if __name__ == "__main__":
    for seat in (1, 2):
        mill(seat)
        gain(seat)
        draw(seat)
        repeat(seat)
        damage(seat)
        print("PASS activation costs, cancellation, draws, life, mill and damage", seat)
