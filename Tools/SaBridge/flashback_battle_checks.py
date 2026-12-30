"""Battlefield flashback spells through the existing two-seat MTGB protocol."""
from frontier_checks import key
from land_smoke import table, KEYS
from static_smoke import main


def creatures(player):
    return [c for c in player["battlefield"] if c["creature"]]


def select(t, kind, spec, src, targets, origin):
    multi = kind in ("predict", "winter", "temporal", "abandon", "clutches", "travel", "dread")
    minimum = {"predict": 1, "temporal": 2}.get(kind, 0)
    before = t.own
    for rollback in (True, False):
        t.choose(key(src))
        req = t.request
        assert req["sourceCardId"] == src["id"]
        if origin == "Graveyard":
            assert req["sourceCard"]["zone"] == origin
        t.choose(key(src), reject=True)
        if multi:
            assert req["kind"] == "InputSelectCardsFromList" and req["message"] == spec["trigger"]
            assert (req["minCount"], req["maxCount"], req["remainingCount"]) == (minimum, 2, minimum)
            assert ("ok" in t.options) == (minimum == 0)
            if minimum:
                t.choose("ok", reject=True)
            if kind == "temporal":
                t.choose(key(creatures(t.opp)[0]), reject=True)
            for i, target in enumerate(targets, 1):
                t.choose(key(target))
                assert t.request["selectedCount"] == i and t.request["remainingCount"] == max(0, minimum-i)
                assert ("ok" in t.options) == (minimum <= i)
                if i == 1 and kind == "winter":
                    t.choose(key(creatures(t.opp)[1]), reject=True)
            if rollback:
                t.choose(key(targets[0]))
                assert t.request["selectedCount"] == 1
            else:
                t.choose("ok")
        else:
            assert req["kind"] == "InputSelectTargets" and req["abilityKind"] == "spell"
            assert req["abilityText"] == spec["trigger"]
            t.choose(key(next(c for c in before["battlefield"] if c["land"])), reject=True)
            if not rollback:
                t.choose(key(targets[0]))
        if rollback:
            t.choose("cancel")
            assert t.own == before and not t.view["stackCount"]
    for view in t.frame["views"]:
        item, = view["stackItems"]
        assert item["source"]["printingKey"] == KEYS[src["name"]] and item["castFrom"] == origin
        assert item["description"] == spec["trigger"]
        assert sorted(x["id"] for x in item["targets"]) == sorted(c["id"] for c in targets)
        assert all(x["kind"] == "card" and x["zone"] == "Battlefield" for x in item["targets"])


def check(name, spec, colors, second):
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("battle_")
    land, body = "Mana Confluence", "Memnite"
    deck = {name: 12, body: 19, land: 29}
    with table(deck, 1, life=100, opponent={body: 60}) as t:
        turn = 1
        need = max(len(colors), len(second))
        for i in range(24):
            turn = 2*i+1
            main(t, turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand", land)
            if i == 0:
                for _ in range(2):
                    t.use("hand", body)
                    main(t, turn)
                for _ in range(2):
                    t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1"
                              and not t.view["stackCount"])
                    t.choose(next(k for k in t.options if k.startswith("card:")))
            elif sum(c["land"] for c in t.own["battlefield"]) >= need:
                break
        else:
            raise AssertionError("not enough mana")
        for repeat, mana in enumerate((colors, second)):
            if repeat:
                turn += 2
                main(t, turn)
                if kind == "sever":
                    t.use("hand", body)
                    main(t, turn)
            pay(t, mana)
            mine, other = creatures(t.own), creatures(t.opp)
            targets = mine[:1]
            if kind in ("predict", "travel", "temporal"):
                targets = mine
            elif kind in ("abandon", "clutches", "dread"):
                targets = other
            elif kind == "winter":
                targets = [other[0], mine[0]]
            elif kind == "respite" and repeat:
                targets = other[:1]
            src = next(c for c in t.own["graveyardCards" if repeat else "hand"] if c["name"] == name)
            old = {c["id"] for c in t.own["graveyardCards"] if c["name"] == name}
            select(t, kind, spec, src, targets, "Graveyard" if repeat else "Hand")
            t.forward(lambda: not t.view["stackCount"])
            if kind == "temporal":
                assert not creatures(t.own)
                t.forward(lambda: t.view["stackCount"] == 1)
                for view in t.frame["views"]:
                    trigger, = view["stackItems"]
                    assert trigger["kind"] == "trigger"
                    assert trigger["description"] == "将以此法放逐的牌在其拥有者的操控下移回战场。"
                t.forward(lambda: not t.view["stackCount"])
            for view in t.frame["views"]:
                a, b = view["players"]
                yard = {c["id"] for c in a["graveyardCards"] if c["name"] == name}
                if repeat:
                    assert yard == old - {src["id"]}
                else:
                    assert old < yard and len(yard-old) == 1
                assert sum(c["name"] == name for c in a["exileCards"]) == repeat
                own, opp = creatures(a), creatures(b)
                if kind in ("predict", "travel", "winter", "glory", "dominance", "ignition"):
                    inc = {"dominance": (2,6)[repeat], "ignition": 2*(repeat+1)}.get(kind, repeat+1)
                    assert own[0]["power"] == own[0]["toughness"] == 1+inc
                    assert own[1]["power"] == 1+((repeat+1) if kind in ("predict", "travel") else
                                                repeat if kind == "glory" else 0)
                    if kind == "winter":
                        assert opp[0]["tapped"] and not opp[1]["tapped"]
                elif kind == "dread":
                    assert all(c["tapped"] for c in opp)
                elif kind == "sever":
                    assert not own and not opp
                elif kind in ("dream", "blink", "respite", "temporal"):
                    new = [c for c in own+opp if c["id"] not in {c["id"] for c in mine+other}]
                    assert len(new) == len(targets) and all(c["printingKey"] == KEYS[body] for c in new)
                    assert new[0]["tapped"] == (kind == "respite" and bool(repeat))
                    assert new[0]["power"] == 1+int(kind == "dream" or (kind == "respite" and not repeat))
                elif kind == "traitor":
                    assert own[0]["power"] == 2

