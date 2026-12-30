"""Copy tokens through MTGB's existing target, payment, reveal and stack messages."""
import re
from frontier_checks import key
from land_smoke import table, KEYS
from static_smoke import main

LAND = "Mana Confluence"
SAC = "在结束步骤开始时，牺牲此衍生物。"


def pick(t, name, spec, src, target, kind, repeat):
    before = t.own
    for cancel in (True, False):
        t.choose(key(src))
        if not target:
            break
        req = t.request
        assert req["kind"] == "InputSelectTargets" and req["sourceCardId"] == src["id"]
        assert req["abilityKind"] == "spell" and req["abilityText"] == spec["trigger"]
        t.choose(key(src), reject=True)
        if kind == "frog" and repeat:
            t.choose(key(next(c for c in before["battlefield"] if c.get("copy"))), reject=True)
        if kind != "photo":
            t.choose(key(next(c for c in before["battlefield"] if c["land"])), reject=True)
        if kind not in ("frog", "photo"):
            t.choose(key(t.opp["battlefield"][0]), reject=True)
        if cancel:
            t.choose("cancel")
            assert t.own == before and not t.view["stackCount"]
            continue
        t.choose(key(target))
    if kind == "kindle" and repeat:
        hand = [c for c in before["hand"] if c["name"] == target["name"]]
        assert len(hand) >= 2
        for cancel in (True, False):
            req = t.request
            assert req["kind"] == "InputSelectCardsFromList" and req["minCount"] == req["maxCount"] == 3
            assert req["message"].endswith("请援三个元素")
            for card in [target, *hand[:2]]:
                t.choose("ok", reject=True)
                t.choose(key(card))
            if cancel:
                t.choose("cancel")
                assert t.own == before and not t.view["stackCount"]
                t.choose(key(src))
                t.choose(key(target))
            else:
                t.choose("ok")
        assert t.request["kind"] == "RevealCards" and t.seat == 2
        assert {c["id"] for c in t.request["previewCards"]} == {c["id"] for c in hand[:2]}
        t.choose("confirm-cards")
        assert t.own["hand"] == before["hand"]
    for view in t.frame["views"]:
        spell, = view["stackItems"]
        assert spell["kind"] == "spell" and spell["source"]["printingKey"] == KEYS[name]
        assert spell["castFrom"] == ("Graveyard" if repeat else "Hand")
        assert spell["description"] == spec["trigger"]
        assert [x["id"] for x in spell["targets"]] == ([target["id"]] if target else [])


def check(name, spec, colors, second):
    from pipeline_smoke import pay
    kind = spec["target"].split("_", 1)[1]
    body = {"kindle": "Flamekin Brawler", "recruit": "Rograkh, Son of Rohgahh",
            "parallel": "Dragon Fodder", "cackle": "Elvish Visionary"}.get(kind, "Ornithopter")
    with table({name: 12, body: 19, LAND: 29}, 1, life=100, opponent={"Memnite": 60}) as t:
        for i in range(max(len(colors), len(second), 3)):
            turn = 2*i+1
            main(t, turn)
            t.use("hand", LAND)
            if i == (1 if kind in ("parallel","cackle") else 0):
                t.use("hand", body)
                main(t, turn)
            if not i:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                t.choose(next(k for k in t.options if k.startswith("card:")))
        for repeat, mana in enumerate((colors, second)):
            if repeat:
                turn += 2
                main(t, turn)
            pay(t, mana)
            src = next(c for c in t.own["graveyardCards" if repeat else "hand"] if c["name"] == name)
            field = t.own["battlefield"]
            previous = {c["id"] for c in field}
            if kind == "parallel":
                target = None
            elif kind == "photo":
                target = field[0] if repeat else t.opp["battlefield"][0]
            elif kind == "frog" and not repeat:
                target = t.opp["battlefield"][0]
            else:
                target = next(c for c in field if c["creature"] and bool(c.get("copy")) ==
                              bool(repeat and kind == "reflect"))
            pick(t, name, spec, src, target, kind, repeat)
            draws = t.own["handCount"]
            t.forward(lambda: not t.view["stackCount"])
            for view in t.frame["views"]:
                a = view["players"][0]
                assert sum(c["name"] == name for c in a["graveyardCards"]) == 1-repeat
                assert sum(c["name"] == name for c in a["exileCards"]) == repeat
                made = [c for c in a["battlefield"] if c["id"] not in previous]
                assert all(c["token"] and c["copy"] and c["ownerSeat"] == 1 and not c["tapped"] for c in made)
                if kind == "parallel":
                    assert len(made) == (4 if repeat else 2)
                    assert all(c["tokenSourcePrintingKey"] == KEYS[body] and c["name"] == "Goblin Token"
                               and not c["printingKey"] and c["power"] == c["toughness"] == 1 for c in made)
                    continue
                copy, = made
                assert copy["printingKey"] == copy["currentArtPrintingKey"] == target["printingKey"]
                assert copy["name"] == target["name"] and copy["manaCost"] == target["manaCost"]
                assert not re.search("[A-Za-z]{3,}", copy["currentRules"]), copy["currentRules"]
                if kind == "recruit":
                    assert "Legendary" not in copy["currentType"] and "Legendary" in target["currentType"]
                if kind == "frog":
                    assert copy["currentType"] == "Artifact Creature Frog"
                    assert copy["power"] == copy["toughness"] == 1 and copy["currentColors"] == 16
                    assert ("FLYING" in copy["keywords"]) == bool(repeat)
                elif kind == "cackle":
                    assert a["handCount"] == draws+1
                elif kind == "photo":
                    assert copy["land"] == bool(repeat)
                elif kind in ("kindle", "electro"):
                    assert copy["hasCopyAbilityChanges"] and copy["copyCurrentAbilityText"].endswith(SAC)
                    assert "HASTE" in copy["keywords"] and "HASTE" not in target["keywords"]
            if kind in ("electro", "kindle"):
                t.forward(lambda: t.view["stackCount"] == 1)
                for view in t.frame["views"]:
                    trig, = view["stackItems"]
                    assert trig["source"]["id"] == copy["id"] and trig["description"] == SAC
                t.forward(lambda: not t.view["stackCount"])
                assert {c["id"] for c in t.own["battlefield"]} == previous

