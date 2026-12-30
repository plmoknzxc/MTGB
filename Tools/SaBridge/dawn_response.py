"""Two-seat response windows against an actual opposing stack item or attacker."""
from delta_spell_protocol import LAND, KEYS, table, play_other, pay, mana_colors
from static_smoke import main
from wave_protocol import _advance

COMBAT = {14237, 14242, 14251, 14286, 14325, 14326, 14343, 14356, 14369}
SHOCK = {14283, 14353}
ABILITY = {14324}
RESPONSE = {14218, 14258, 14277, 14282, 14308, 14323, 14327, 14329, 14341, 14365}
EXILE = {14277, 14325, 14341, 14365}


def _opposing_turn(t, turn):
    t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
              and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")


def _setup(t, i, cost, foe, land, needed):
    turns = max(len(cost), needed + int(i in COMBAT | ABILITY))
    for turn in range(1, turns + 1):
        main(t, 2 * turn - 1)
        t.use("hand", LAND)
        _opposing_turn(t, 2 * turn)
        if turn <= needed:
            play_other(t, land)
        if turn == needed and i in COMBAT | ABILITY:
            play_other(t, foe)
            _opposing_turn(t, 2 * turn)
    if i in COMBAT:
        t.forward(lambda: t.seat == 2 and t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.seat == 1)
        attacker, = [c for c in t.opp["battlefield"] if c["attacking"]]
        assert attacker["printingKey"] == KEYS[foe]
        return attacker["id"]
    if i in ABILITY:
        source, = [c for c in t.opp["battlefield"] if c["name"] == foe]
        t.choose(f"card:{source['id']}")
    else:
        play_other(t, foe)
    if foe == "Stone Rain":
        t.choose("card:" + str(t.own["battlefield"][0]["id"]))
    if i in SHOCK | ABILITY:
        t.choose("player:1")
    t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
    original, = t.view["stackItems"]
    assert original["source"]["printingKey"] == KEYS[foe]
    return original["id"]


def _verify(t, i, name, foe, before, own, target):
    for v in t.frame["views"]:
        a, b = v["players"]
        assert sum(c["printingKey"] == KEYS[name] for c in a["graveyardCards"]) == 1
        assert a["life"] == own["life"] + {14237: 2, 14283: -1}.get(i, 0)
        assert b["life"] == before["life"] + {14242: 2, 14258: -2, 14283: -2,
                                             14324: -1, 14353: -2}.get(i, 0)
        draws = {14308: 2, 14324: 1, 14326: 1}.get(i, 0)
        assert a["libraryCount"] == own["libraryCount"] - draws
        if i == 14218:
            token, = [c for c in a["battlefield"] if c.get("token")]
            assert token["tokenSourcePrintingKey"] == KEYS[name]
            assert (token["power"], token["toughness"]) == (1, 1)
        if i == 14329:
            assert a["handCount"] == own["handCount"] - 2
        if i == 14251:
            attacker, = [c for c in b["battlefield"] if c["id"] == target]
            assert (attacker["power"], attacker["toughness"]) == (4, 4)
            assert "TRAMPLE" in attacker["keywords"]
        if i in EXILE:
            assert any(c["printingKey"] == KEYS[foe] for c in b["exileCards"])
        elif i in RESPONSE | SHOCK | {14237, 14286}:
            assert b["graveyard"].count(foe) == before["graveyard"].count(foe) + 1
        elif i == 14242:
            assert b["libraryCount"] == before["libraryCount"] + 1
        elif i == 14343:
            assert any(c["name"] == foe and not c["tapped"] for c in a["battlefield"])
        else:
            assert any(c["printingKey"] == KEYS[foe] for c in b["battlefield"])
    if i in {14251, 14326, 14343, 14356, 14369}:
        # Wait through damage or the delayed sacrifice before inspecting either seat.
        if i == 14343:
            t.forward(lambda: t.view["turn"] % 2 == 1 and t.view["phase"] == "MAIN1")
        else:
            t.forward(lambda: t.view["phase"] == "MAIN2")
        for v in t.frame["views"]:
            a, b = v["players"]
            if i == 14343:
                assert b["graveyard"].count(foe) == before["graveyard"].count(foe) + 1
            assert a["life"] == own["life"] + {14251: -4, 14343: 2, 14356: -2}.get(i, 0)


def check(name, spec):
    i = spec["fixture"]
    assert spec["lane"] == "spell" and i in COMBAT | SHOCK | ABILITY | RESPONSE
    if i in SHOCK:
        foe, land, needed = "Shock", "Mountain", 1
    elif i in ABILITY:
        foe, land, needed = "Prodigal Sorcerer", "Island", 3
    else:
        foe, land, needed = "Runeclaw Bear", "Forest", 2
    # Seed 819 reveals a two-mana card after Judge Unworthy's scry.
    copies = 18 if i == 14286 else 12
    with table({name: copies, LAND: 60 - copies}, 1, life=40, opponent={land: 36, foe: 24}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = mana_colors(card, 0)
        target = _setup(t, i, cost, foe, land, needed)
        before = t.opp
        pay(t, cost)
        own = t.own
        t.use("hand", name)
        seen = False
        discarded = False
        for _ in range(70):
            if not seen and any(x["source"]["name"] == name for x in t.view["stackItems"]):
                for v in t.frame["views"]:
                    spell, = [x for x in v["stackItems"] if x["source"]["printingKey"] == KEYS[name]]
                    assert spell["kind"] == "spell"
                    obj, = spell["targets"]
                    if i in COMBAT:
                        assert obj["id"] == target
                    else:
                        assert obj["stackId"] == target
                        original, = [x for x in v["stackItems"] if x["id"] == target]
                        assert original["source"]["printingKey"] == KEYS[foe]
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                return _verify(t, i, name, foe, before, own, target)
            key = f"card:{target}" if i in COMBAT else f"stack:{target}"
            if not seen and key in t.options:
                t.choose(key)
            elif i in SHOCK | ABILITY and "player:2" in t.options:
                t.choose("player:2")
            elif i == 14329 and seen and not discarded and t.request["kind"] == "InputSelectCardsFromList":
                t.choose(next(k for k in t.options if k.startswith("card:")))
                discarded = True
            elif "no" in t.options and t.seat == 2:
                t.choose("no")
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))


def check_additional(name, spec):
    i = spec["fixture"]
    helper, color = {
        14217: ("Tome Scour", "U"),
        14313: ("Swords to Plowshares", "W"),
        14342: ("Shock", "R"),
    }[i]
    other = {14313: {"Memnite": 60}, 14342: {"Mountain": 36, "Shock": 24}}.get(i)
    with table({name: 12, helper: 12, LAND: 36}, 1, life=40, opponent=other) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = mana_colors(card, 0)
        t.use("hand", LAND)
        _opposing_turn(t, 2)
        if i == 14313:
            for _ in range(2):
                play_other(t, "Memnite")
                _opposing_turn(t, 2)
        elif i == 14342:
            play_other(t, "Mountain")
            play_other(t, "Shock")
            t.choose("player:1")
            _opposing_turn(t, 2)
        main(t, 3)
        t.use("hand", LAND)
        pay(t, color)
        t.use("hand", helper)
        if i == 14313:
            t.choose("card:" + str(t.opp["battlefield"][0]["id"]))
        else:
            t.choose("player:1" if i == 14217 else "player:2")
        main(t, 3)
        for j in range(2, max(3, len(cost))):
            main(t, 2 * j + 1)
            t.use("hand", LAND)
        if i == 14217:
            assert len(t.own["graveyard"]) == 6
            targets = []
        elif i == 14313:
            assert t.opp["exileCards"][0]["name"] == "Memnite"
            targets = [t.opp["battlefield"][0]["id"]]
        else:
            targets = [next(c["id"] for c in p["graveyardCards"] if c["name"] == "Shock")
                       for p in (t.own, t.opp)]
        pay(t, cost)
        before = t.own["libraryCount"]
        costs = sorted(c["printingKey"] for c in t.own["graveyardCards"])
        t.use("hand", name)
        seen = copies = False
        for _ in range(100):
            if not seen and any(x["source"]["name"] == name for x in t.view["stackItems"]):
                for v in t.frame["views"]:
                    spell, = [x for x in v["stackItems"] if x["source"]["printingKey"] == KEYS[name]]
                    assert spell["kind"] == "spell"
                    assert [c["id"] for c in spell["targets"]] == targets
                    a, b = v["players"]
                    if i == 14217:
                        assert sorted(c["printingKey"] for c in a["exileCards"]) == costs
                        assert len(costs) == 6 and not a["graveyardCards"]
                    elif i == 14313:
                        assert not b["exileCards"] and b["graveyard"] == ["Memnite"]
                seen = True
            elif seen and i == 14342 and t.view["stackCount"] == 2:
                for v in t.frame["views"]:
                    assert len({x["id"] for x in v["stackItems"]}) == 2
                    for x in v["stackItems"]:
                        assert x["kind"] == "spell" and x["source"]["name"] == "Shock"
                        assert x["targets"][0]["playerSeat"] == 2
                copies = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for v in t.frame["views"]:
                    a, b = v["players"]
                    if i == 14217:
                        eye, = [c for c in a["battlefield"] if c["printingKey"] == KEYS[name]]
                        assert (eye["power"], eye["toughness"]) == (5, 5)
                    elif i == 14313:
                        assert not b["battlefield"] and b["graveyard"] == ["Memnite"] * 2
                        assert any(c["printingKey"] == KEYS[name] for c in a["graveyardCards"])
                    else:
                        assert copies and b["life"] == 34
                        assert {c["name"] for c in a["exileCards"]} == {name, "Shock"}
                        assert [c["name"] for c in b["exileCards"]] == ["Shock"]
                if i == 14217:
                    _manifest(t, name, before)
                return
            _advance(t)
        raise AssertionError((name, t.options))


def _manifest(t, name, before):
    trigger = False
    for _ in range(60):
        if t.view["stackCount"]:
            for v in t.frame["views"]:
                item, = v["stackItems"]
                assert item["kind"] == "trigger" and item["source"]["printingKey"] == KEYS[name]
            trigger = True
        elif trigger and t.request["kind"] == "InputPassPriority":
            for v in t.frame["views"]:
                a = v["players"][0]
                assert a["libraryCount"] == before - 2 and len(a["graveyardCards"]) == 1
                hidden, = [c for c in a["battlefield"] if c.get("faceDown")]
                assert (hidden["power"], hidden["toughness"]) == (2, 2)
            return
        _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))
